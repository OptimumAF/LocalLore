import { readFile } from "node:fs/promises";
import { createInterface } from "node:readline";
import { sessionPaths, request, start, serve } from "./player-session.mjs";

const [name, command, raw] = process.argv.slice(2);
const commands = [
    "discover",
    "title",
    "begin",
    "library",
    "resume",
    "studio",
    "view",
    "inspect",
    "draft",
    "send",
    "record",
    "source",
    "click",
    "fill",
    "audience",
    "toggle",
    "details",
    "select",
    "viewport",
    "layout",
    "key",
    "capture",
    "errors",
    "ping",
    "stop",
];
async function call(name, cmd, args = {}) {
    if (cmd === "start") return start(name, args);
    if (!commands.includes(cmd))
        throw Error("Unknown command. Use help for the available commands.");
    const paths = await sessionPaths(name);
    const { token } = JSON.parse(await readFile(paths.descriptor, "utf8"));
    return request(paths, token, cmd, args);
}
async function mcp() {
    const lines = createInterface({ input: process.stdin });
    for await (const line of lines) {
        let id = null;
        try {
            const msg = JSON.parse(line);
            id = msg.id;
            if (id === undefined) continue;
            let result;
            if (msg.method === "initialize")
                result = {
                    protocolVersion: [
                        "2024-11-05",
                        "2025-03-26",
                        "2025-06-18",
                        "2025-11-25",
                    ].includes(msg.params?.protocolVersion)
                        ? msg.params.protocolVersion
                        : "2025-11-25",
                    capabilities: { tools: {} },
                    serverInfo: { name: "locallore-player", version: "1.0.0" },
                };
            else if (msg.method === "ping") result = {};
            else if (msg.method === "tools/list")
                result = {
                    tools: [
                        {
                            name: "locallore_player",
                            description:
                                "Operate an isolated LocalLore player. Read view/inspect to find controls. send commits an ordinary player turn.",
                            inputSchema: {
                                type: "object",
                                properties: {
                                    session: { type: "string" },
                                    command: { enum: ["start", ...commands] },
                                    args: { type: "object" },
                                },
                                required: ["session", "command"],
                            },
                        },
                    ],
                };
            else if (
                msg.method === "tools/call" &&
                msg.params?.name === "locallore_player"
            ) {
                const a = msg.params.arguments;
                try {
                    result = {
                        content: [
                            {
                                type: "text",
                                text: JSON.stringify(
                                    await call(a.session, a.command, a.args),
                                ),
                            },
                        ],
                    };
                } catch (e) {
                    result = {
                        isError: true,
                        content: [{ type: "text", text: e.message }],
                    };
                }
            } else {
                console.log(
                    JSON.stringify({
                        jsonrpc: "2.0",
                        id,
                        error: { code: -32601, message: "Method not found" },
                    }),
                );
                continue;
            }
            console.log(JSON.stringify({ jsonrpc: "2.0", id, result }));
        } catch (e) {
            console.log(
                JSON.stringify({
                    jsonrpc: "2.0",
                    id,
                    error: { code: -32603, message: e.message },
                }),
            );
        }
    }
}
try {
    const args = raw ? JSON.parse(raw) : {};
    if (name === "mcp") await mcp();
    else if (command === "serve" && process.send) {
        const { createPlayer } = await import("./player-reader.mjs");
        await serve(name, args, createPlayer);
    } else if (!command || name === "help")
        console.log(
            JSON.stringify({
                usage: "node apps/desktop/player.mjs SESSION COMMAND [JSON]",
                commands: ["start", ...commands],
                adapter: "node apps/desktop/player.mjs mcp",
            }),
        );
    else console.log(JSON.stringify(await call(name, command, args)));
} catch (error) {
    if (process.send) process.send({ error: error.message });
    else console.error(JSON.stringify({ error: error.message }));
    process.exitCode = 1;
}
