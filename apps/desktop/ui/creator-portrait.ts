const maxFileBytes = 8 * 1024 * 1024;
const maxSourcePixels = 18_000_000;

export function usesNativePortraitPicker(): boolean {
    return (
        "__TAURI_INTERNALS__" in window &&
        navigator.userAgent.includes("Windows")
    );
}

export async function chooseCreatorPortrait(
    maxEdge = 600,
): Promise<string | undefined> {
    let bytes: unknown;
    try {
        bytes = await window.__TAURI__.core.invoke("creator_portrait_pick");
    } catch (failure) {
        const message =
            failure === "InvalidPortrait"
                ? "Choose a JPG, PNG, or WebP image up to 8 MB."
                : failure === "PortraitReadFailed"
                  ? "This portrait image could not be opened."
                  : "The portrait file picker could not be opened.";
        throw new Error(message);
    }
    if (
        Array.isArray(bytes) &&
        bytes.length <= maxFileBytes &&
        bytes.every(
            (byte) => Number.isInteger(byte) && byte >= 0 && byte <= 255,
        )
    ) {
        // Tauri's postMessage fallback serializes a raw response as a byte array.
        bytes = Uint8Array.from(bytes).buffer;
    }
    if (!(bytes instanceof ArrayBuffer)) {
        throw new Error("This portrait image could not be opened.");
    }
    if (bytes.byteLength === 0) return undefined;
    return readCreatorPortrait(new Blob([bytes]), maxEdge);
}

function recognized(bytes: Uint8Array): boolean {
    const tag = (start: number, length: number) =>
        String.fromCharCode(...bytes.slice(start, start + length));
    return (
        (bytes[0] === 0xff && bytes[1] === 0xd8 && bytes[2] === 0xff) ||
        (bytes[0] === 0x89 && tag(1, 7) === "PNG\r\n\x1a\n") ||
        (tag(0, 4) === "RIFF" && tag(8, 4) === "WEBP")
    );
}

export async function readCreatorPortrait(
    file: Blob,
    maxEdge = 600,
): Promise<string> {
    if (
        file.size > maxFileBytes ||
        !recognized(new Uint8Array(await file.slice(0, 12).arrayBuffer()))
    )
        throw new Error("Choose a JPG, PNG, or WebP image up to 8 MB.");

    let picture: ImageBitmap;
    try {
        picture = await createImageBitmap(file);
    } catch {
        throw new Error("This portrait image could not be opened.");
    }
    try {
        if (
            !picture.width ||
            !picture.height ||
            picture.width * picture.height > maxSourcePixels
        )
            throw new Error("Choose a portrait under 18 megapixels.");
        const scale = Math.min(
            1,
            maxEdge / Math.max(picture.width, picture.height),
        );
        const canvas = document.createElement("canvas");
        canvas.width = Math.max(1, Math.round(picture.width * scale));
        canvas.height = Math.max(1, Math.round(picture.height * scale));
        const context = canvas.getContext("2d");
        if (!context)
            throw new Error("This portrait image could not be resized.");
        context.drawImage(picture, 0, 0, canvas.width, canvas.height);
        const image = canvas.toDataURL("image/webp", 0.78);
        if (
            !image.startsWith("data:image/webp;base64,") ||
            image.length > 240_000
        )
            throw new Error("Choose a smaller portrait image.");
        return image;
    } finally {
        picture.close();
    }
}
