import type { CreatorDraft } from "./creator-library";

export function titleCover(
    title: Pick<CreatorDraft, "sceneImages" | "portrait">,
) {
    return (
        title.sceneImages?.find(({ id }) => id === "cover")?.src ??
        title.portrait
    );
}
