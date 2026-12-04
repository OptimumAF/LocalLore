"""Run a release command on an unseen Windows desktop. Never switch the input desktop."""
import argparse
import ctypes as ct
from ctypes import wintypes as wt
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import uuid

if os.name != "nt":
    raise SystemExit("This launcher requires Windows.")

user, kernel = ct.WinDLL("user32", use_last_error=True), ct.WinDLL("kernel32", use_last_error=True)

def api(dll, name, result, *arguments):
    fn = getattr(dll, name)
    fn.restype, fn.argtypes = result, arguments
    return fn

def require(ok):
    if not ok:
        raise ct.WinError(ct.get_last_error())
    return ok

class Startup(ct.Structure):
    _fields_ = [
        ("cb", wt.DWORD), ("reserved", wt.LPWSTR), ("desktop", wt.LPWSTR), ("title", wt.LPWSTR),
        ("x", wt.DWORD), ("y", wt.DWORD), ("width", wt.DWORD), ("height", wt.DWORD),
        ("cols", wt.DWORD), ("rows", wt.DWORD), ("fill", wt.DWORD), ("flags", wt.DWORD),
        ("show", wt.WORD), ("reservedSize", wt.WORD), ("reservedBytes", ct.c_void_p),
        ("stdin", wt.HANDLE), ("stdout", wt.HANDLE), ("stderr", wt.HANDLE),
    ]

class Process(ct.Structure):
    _fields_ = [("process", wt.HANDLE), ("thread", wt.HANDLE), ("pid", wt.DWORD), ("tid", wt.DWORD)]

create_desktop = api(user, "CreateDesktopW", wt.HANDLE, wt.LPCWSTR, wt.LPCWSTR, ct.c_void_p, wt.DWORD, wt.DWORD, ct.c_void_p)
close_desktop = api(user, "CloseDesktop", wt.BOOL, wt.HANDLE)
desktop_for_thread = api(user, "GetThreadDesktop", wt.HANDLE, wt.DWORD)
object_info = api(user, "GetUserObjectInformationW", wt.BOOL, wt.HANDLE, ct.c_int, ct.c_void_p, wt.DWORD, ct.POINTER(wt.DWORD))
current_thread = api(kernel, "GetCurrentThreadId", wt.DWORD)
foreground = api(user, "GetForegroundWindow", wt.HWND)
console = api(kernel, "GetConsoleWindow", wt.HWND)
visible = api(user, "IsWindowVisible", wt.BOOL, wt.HWND)
new_process = api(kernel, "CreateProcessW", wt.BOOL, wt.LPCWSTR, wt.LPWSTR, ct.c_void_p, ct.c_void_p, wt.BOOL, wt.DWORD, ct.c_void_p, wt.LPCWSTR, ct.POINTER(Startup), ct.POINTER(Process))
close = api(kernel, "CloseHandle", wt.BOOL, wt.HANDLE)
wait = api(kernel, "WaitForSingleObject", wt.DWORD, wt.HANDLE, wt.DWORD)
exit_code = api(kernel, "GetExitCodeProcess", wt.BOOL, wt.HANDLE, ct.POINTER(wt.DWORD))

def desktop_name():
    buf, needed = ct.create_unicode_buffer(256), wt.DWORD()
    require(object_info(desktop_for_thread(current_thread()), 2, buf, ct.sizeof(buf), ct.byref(needed)))
    return buf.value

def run(name, command, cwd):
    import msvcrt
    from contextlib import ExitStack
    desktop = require(create_desktop(name, None, None, 0, 0x0001 | 0x0002 | 0x0040 | 0x0080, None))
    try:
        executable = shutil.which(command[0])
        if not executable:
            raise FileNotFoundError(command[0])
        si, pi = Startup(), Process()
        si.cb, si.desktop = ct.sizeof(si), name
        si.flags, si.show = 0x100 | 1, 0  # STARTF_USESTDHANDLES, STARTF_USESHOWWINDOW, SW_HIDE
        with ExitStack() as streams:
            for fd, attr in enumerate(("stdin", "stdout", "stderr")):
                try:
                    handle = msvcrt.get_osfhandle(fd)
                    if handle in (-1, -2): raise OSError()
                except OSError:
                    stream = streams.enter_context(open(os.devnull, "rb" if fd == 0 else "wb"))
                    handle = msvcrt.get_osfhandle(stream.fileno())
                inherited = os.get_handle_inheritable(handle)
                os.set_handle_inheritable(handle, True)
                streams.callback(os.set_handle_inheritable, handle, inherited)
                setattr(si, attr, handle)
            line = ct.create_unicode_buffer(subprocess.list2cmdline(command))
            require(new_process(executable, line, None, None, True, 0x08000000, None, str(cwd), ct.byref(si), ct.byref(pi)))
        close(pi.thread)
        try:
            if wait(pi.process, 0xFFFFFFFF) != 0:
                raise ct.WinError(ct.get_last_error())
            result = wt.DWORD()
            require(exit_code(pi.process, ct.byref(result)))
            return result.value
        finally:
            close(pi.process)
    finally:
        close_desktop(desktop)

def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("--cwd", type=Path, default=Path.cwd())
    p.add_argument("--probe", action="store_true")
    p.add_argument("--probe-child", metavar="EXPECTED", help=argparse.SUPPRESS)
    p.add_argument("command", nargs=argparse.REMAINDER)
    a = p.parse_args()
    if a.probe_child:
        name = desktop_name()
        ok = name == a.probe_child and not visible(console())
        print(json.dumps({"desktop":name,"matches_requested_desktop":name==a.probe_child,"visible_console":bool(visible(console()))}), flush=True)
        return 0 if ok else 1
    cwd = a.cwd.resolve(strict=True)
    if cwd.drive.upper() != "D:":
        p.error("The release command must run on D:.")
    os.environ.update(TEMP=r"D:\Dev\_Temp", TMP=r"D:\Dev\_Temp", GH_PROMPT_DISABLED="1", GIT_TERMINAL_PROMPT="0", GCM_INTERACTIVE="never")
    name = "LocalLoreBackground-" + uuid.uuid4().hex
    command = a.command[1:] if a.command[:1] == ["--"] else a.command
    if a.probe:
        console_visible = bool(visible(console()))
        before = foreground()
        rc = run(name, [sys.executable, str(Path(__file__).resolve()), "--probe-child", name], cwd)
        print(json.dumps({
            "launcher_console_visible": console_visible,
            "foreground_unchanged_during_probe": before == foreground(),
        }), flush=True)
        return rc
    if not command:
        p.error("Specify -- and a command, or --probe.")
    return run(name, command, cwd)

if __name__ == "__main__":
    sys.exit(main())
