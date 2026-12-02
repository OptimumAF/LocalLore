import net from "node:net";
import path from "node:path";
import { createHash, randomBytes } from "node:crypto";
import { mkdir, readFile, realpath, writeFile, rm } from "node:fs/promises";
import { createInterface } from "node:readline";
import { spawn } from "node:child_process";
import { fileURLToPath } from "node:url";

const script = fileURLToPath(new URL("./player.mjs", import.meta.url));

export async function sessionPaths(name) {
    if (!/^[a-z][a-z0-9-]{0,47}$/.test(name))
        throw Error("Use a short lowercase session name.");
    const root = path.resolve(
        process.env.LOCALLORE_AGENT_ROOT || "D:/Dev/LocalLore-Agent",
    );
    if (process.platform !== "win32" || !/^D:\\/i.test(root))
        throw Error("Choose an agent root on the physical D: drive.");
    const profile = path.join(root, "agent-profiles", name);
    // Check each existing ancestor before creating anything underneath it.
    let parent = path.parse(profile).root;
    for (const part of profile.slice(parent.length).split(path.sep)) {
        parent = path.join(parent, part);
        try {
            await mkdir(parent);
        } catch (e) {
            if (e.code !== "EEXIST") throw e;
        }
        if ((await realpath(parent)).toLowerCase() !== parent.toLowerCase())
            throw Error("Agent profile path contains a redirect.");
    }
    const socket =
        "\\\\.\\pipe\\locallore-agent-" +
        createHash("sha256")
            .update(profile.toLowerCase())
            .digest("hex")
            .slice(0, 32);
    return { profile, socket, descriptor: path.join(profile, "session.json") };
}

export function request(paths, token, command, args = {}) {
    return new Promise((resolve, reject) => {
        const client = net.connect(paths.socket);
        const timer = setTimeout(
            () =>
                client.destroy(
                    Error(
                        "No response. Inspect the session before resending a turn.",
                    ),
                ),
            180000,
        );
        let settled = false;
        function complete(error, result) {
            if (settled) return;
            settled = true;
            clearTimeout(timer);
            client.destroy();
            error ? reject(error) : resolve(result);
        }
        client.once("connect", () =>
            client.write(JSON.stringify({ token, command, args }) + "\n"),
        );
        createInterface({ input: client }).once("line", (line) => {
            try {
                const r = JSON.parse(line);
                complete(r.error ? Error(r.error) : null, r.result);
            } catch (error) {
                complete(error);
            }
        });
        client.on("error", (error) => complete(error));
        client.on("close", () =>
            complete(
                Error(
                    "Session disconnected. Inspect saved turns before retrying.",
                ),
            ),
        );
    });
}

export async function start(name, args) {
    const paths = await sessionPaths(name);
    try {
        const existing = JSON.parse(await readFile(paths.descriptor, "utf8"));
        const status = await request(paths, existing.token, "ping");
        if (
            (args.exe && path.resolve(args.exe) !== status.exe) ||
            (args.dist && path.resolve(args.dist) !== status.dist)
        )
            throw Error(
                "This session is running another build. Stop it before changing executable or renderer.",
            );
        if (status) return { ...status, alreadyRunning: true };
    } catch (error) {
        if (!["ENOENT", "ECONNREFUSED"].includes(error.code)) throw error;
    }
    if (!args.exe && !process.env.LOCALLORE_AGENT_EXE) {
        const config = path.join(
            path.dirname(path.dirname(paths.profile)),
            "candidate.json",
        );
        try {
            args = { ...JSON.parse(await readFile(config, "utf8")), ...args };
        } catch (error) {
            if (error.code === "ENOENT")
                throw Error(
                    "Specify a player-stdio executable using the start JSON or LOCALLORE_AGENT_EXE. See docs/steam/BACKGROUND_PLAYER.md.",
                );
            throw error;
        }
    }
    const proc = spawn(
        process.execPath,
        [script, name, "serve", JSON.stringify(args)],
        {
            detached: true,
            windowsHide: true,
            stdio: ["ignore", "ignore", "ignore", "ipc"],
            env: { ...process.env, TEMP: "D:/Dev/_Temp", TMP: "D:/Dev/_Temp" },
        },
    );
    return new Promise((resolve, reject) => {
        const timer = setTimeout(() => {
            proc.disconnect();
            proc.unref();
            reject(Error("Startup timed out. Check session status."));
        }, 90000);
        proc.once("error", (error) => {
            clearTimeout(timer);
            reject(error);
        });
        proc.once("exit", (code) => {
            clearTimeout(timer);
            reject(Error("Session exited during startup: " + code));
        });
        proc.once("message", (m) => {
            clearTimeout(timer);
            proc.disconnect();
            proc.unref();
            m.error ? reject(Error(m.error)) : resolve(m.result);
        });
    });
}

export async function serve(name, options, createPlayer) {
    const paths = await sessionPaths(name);
    const token = randomBytes(32).toString("hex");
    let player,
        queue = Promise.resolve(),
        stopping = false;
    const server = net.createServer((socket) => {
        socket.setEncoding("utf8");
        socket.on("error", () => {});
        let buffer = "";
        socket.setTimeout(180000, () => socket.destroy());
        socket.on("data", (chunk) => {
            buffer += chunk.toString("utf8");
            if (buffer.length > 2_000_000) return socket.destroy();
            if (!buffer.includes("\n")) return;
            socket.removeAllListeners("data");
            const handle = async () => {
                const req = JSON.parse(buffer);
                if (req.token !== token || stopping)
                    throw Error("Session unavailable.");
                if (req.command === "ping")
                    return {
                        session: name,
                        running: true,
                        pid: process.pid,
                        ...player.identity,
                    };
                if (req.command === "stop") {
                    stopping = true;
                    await player.close();
                    await rm(paths.descriptor, { force: true });
                    server.close();
                    return { stopped: name };
                }
                return player.run(req.command, req.args || {});
            };
            queue = queue.then(handle).then(
                (result) => socket.end(JSON.stringify({ result }) + "\n"),
                (error) =>
                    socket.end(
                        JSON.stringify({
                            error: String(error.message || error),
                        }) + "\n",
                    ),
            );
        });
    });
    await new Promise((resolve, reject) => {
        server.once("error", reject);
        server.listen(paths.socket, resolve);
    });
    try {
        player = await createPlayer(paths, options);
        await writeFile(
            paths.descriptor,
            JSON.stringify({ token, pid: process.pid }),
            { mode: 0o600 },
        );
        process.send?.({
            result: {
                session: name,
                pid: process.pid,
                profile: paths.profile,
                ...player.identity,
            },
        });
    } catch (error) {
        server.close();
        throw error;
    }
}
