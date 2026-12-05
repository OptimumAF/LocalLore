// Fixed packaged resource staging; never stages or downloads model weights.
import {
    lstat,
    mkdir,
    readFile,
    rename,
    rmdir,
    unlink,
    writeFile,
} from "node:fs/promises";
import { createHash } from "node:crypto";
import path from "node:path";
import { fileURLToPath } from "node:url";
const root = fileURLToPath(new URL(".", import.meta.url));
const source = process.env.LOCALLORE_D04_WORKER_SOURCE;
if (!source)
    throw new Error(
        "Set LOCALLORE_D04_WORKER_SOURCE to the reviewed fixed native build artifact.",
    );
const expected =
    "b5dd124e484c67c9dda5aebb2cdff1878ccefd0fba99aba4788e00a166f68434";
const vulkanSource = process.env.LOCALLORE_D04_VULKAN_WORKER_SOURCE;
const vulkanSha = process.env.LOCALLORE_D04_VULKAN_WORKER_SHA256;
const vulkanWorker = "locallore-llama-worker-vulkan.exe";
const vulkanChecksum = "vulkan-worker.sha256";
const bytes = await readFile(source);
if (
    bytes.length > 16 * 1024 * 1024 ||
    createHash("sha256").update(bytes).digest("hex") !== expected
)
    throw new Error("UnapprovedWorker");

let vulkanBytes;
if (vulkanSource !== undefined || vulkanSha !== undefined) {
    if (
        !vulkanSource ||
        vulkanSha?.length !== 64 ||
        !/^[0-9a-f]+$/.test(vulkanSha)
    )
        throw new Error(
            "Supply LOCALLORE_D04_VULKAN_WORKER_SOURCE and its independently reviewed lowercase LOCALLORE_D04_VULKAN_WORKER_SHA256 together.",
        );
    const input = path.resolve(vulkanSource);
    const cap = 64 * 1024 * 1024;
    const info = await lstat(input);
    if (!info.isFile() || info.size > cap)
        throw new Error("UnapprovedVulkanWorker");
    for (
        let ancestor = path.dirname(input);
        ;
        ancestor = path.dirname(ancestor)
    ) {
        if ((await lstat(ancestor)).isSymbolicLink())
            throw new Error("UnapprovedVulkanWorker");
        if (ancestor === path.dirname(ancestor)) break;
    }
    vulkanBytes = await readFile(input);
    if (
        vulkanBytes.length > cap ||
        vulkanBytes[0] !== 0x4d ||
        vulkanBytes[1] !== 0x5a ||
        createHash("sha256").update(vulkanBytes).digest("hex") !== vulkanSha
    )
        throw new Error("UnapprovedVulkanWorker");
}

async function removeIfPresent(file) {
    try {
        await unlink(file);
    } catch (error) {
        if (error.code !== "ENOENT") throw error;
    }
}

for (const destination of [
    path.join(root, "src-tauri", "runtime"),
    path.join(
        process.env.LOCALLORE_D04_TARGET_DIR ??
            path.join(root, "src-tauri", "target"),
        "debug",
        "runtime",
    ),
]) {
    await mkdir(destination, { recursive: true });
    await writeFile(
        path.join(destination, "locallore-llama-worker.exe"),
        bytes,
    );
    const pending = path.join(destination, ".vulkan-worker-staging");
    const worker = path.join(destination, vulkanWorker);
    const checksum = path.join(destination, vulkanChecksum);
    await mkdir(pending);
    try {
        if (vulkanBytes) {
            await writeFile(path.join(pending, vulkanWorker), vulkanBytes);
            await writeFile(
                path.join(pending, vulkanChecksum),
                `${vulkanSha}\n`,
            );
        }
        // Invalidate the previous pair first and publish the checksum last.
        await removeIfPresent(checksum);
        if (vulkanBytes) {
            await rename(path.join(pending, vulkanWorker), worker);
            await rename(path.join(pending, vulkanChecksum), checksum);
        } else {
            await removeIfPresent(worker);
        }
    } finally {
        await removeIfPresent(path.join(pending, vulkanChecksum));
        await removeIfPresent(path.join(pending, vulkanWorker));
        await rmdir(pending);
    }
}
console.log(
    vulkanBytes
        ? `Staged reviewed CPU and Vulkan workers (${vulkanSha}); no model bytes copied.`
        : "Staged reviewed fixed CPU worker; no model bytes copied.",
);
