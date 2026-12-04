import { spawn } from "node:child_process";
import { fileURLToPath, pathToFileURL } from "node:url";

const process = globalThis.process;
const launcher = fileURLToPath(new URL("./windows-background.py", import.meta.url));

export function launchWindowsBackground(args, {
    cwd = process?.cwd(),
    python = process?.env.LOCALLORE_BACKGROUND_PYTHON || "py.exe",
} = {}) {
    return spawn(python, ["-B", launcher, ...args], {
        cwd,
        shell: false,
        windowsHide: true,
        stdio: ["ignore", "pipe", "pipe"],
    });
}

if (process?.argv[1] && pathToFileURL(process.argv[1]).href === import.meta.url) {
    const child = launchWindowsBackground(process.argv.slice(2));
    child.stdout.pipe(process.stdout);
    child.stderr.pipe(process.stderr);
    child.once("error", (error) => {
        console.error(error.message);
        process.exitCode = 1;
    });
    child.once("exit", (code) => {
        process.exitCode = code ?? 1;
    });
}
