import type { PlayView } from "./model";

export function lastItemGift(play: PlayView, item: string) {
    for (let index = play.receipts.length - 1; index >= 0; index--) {
        const { events } = play.receipts[index];
        for (let offset = events.length - 1; offset >= 0; offset--) {
            const { outcome, sequence } = events[offset];
            if (
                outcome &&
                typeof outcome === "object" &&
                !Array.isArray(outcome) &&
                outcome.effect === "given" &&
                outcome.item === item &&
                outcome.from === play.player.observer &&
                typeof outcome.to === "string"
            )
                return { recipient: outcome.to, sequence };
        }
    }
    return null;
}
