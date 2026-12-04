import { open } from "node:fs/promises";

async function requireWindowsGuiBrowser(executablePath) {
    const image = await open(executablePath, "r").catch((error) => {
        if (error.code !== "ENOENT") throw error;
        throw Error("Install the pinned full Chromium build with npx playwright install --no-shell chromium.");
    });
    try {
        const dos = Buffer.alloc(64);
        const { bytesRead } = await image.read(dos, 0, dos.length, 0);
        if (bytesRead === dos.length && dos.toString("ascii", 0, 2) === "MZ") {
            const offset = dos.readUInt32LE(60);
            const pe = Buffer.alloc(94);
            const header = await image.read(pe, 0, pe.length, offset);
            if (
                offset >= dos.length &&
                header.bytesRead === pe.length &&
                pe.readUInt32LE(0) === 0x00004550 &&
                pe.readUInt16LE(20) >= 70 &&
                [0x10b, 0x20b].includes(pe.readUInt16LE(24)) &&
                pe.readUInt16LE(92) === 2
            ) return;
        }
        throw Error("LocalLore requires a Windows GUI-subsystem Chromium build for background rendering.");
    } finally {
        await image.close();
    }
}

export async function ownedChromiumOptions(chromium, options = {}) {
    if (process.platform !== "win32") return { ...options, headless: true };

    // Playwright's default headless shell is a console executable on Windows.
    // The matching full Chromium is a GUI executable and still uses headless mode.
    const executablePath = chromium.executablePath();
    await requireWindowsGuiBrowser(executablePath);
    return { ...options, executablePath, channel: "chromium", headless: true };
}
