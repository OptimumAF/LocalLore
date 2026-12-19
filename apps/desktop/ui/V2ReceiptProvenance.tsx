import type { V2Receipt } from "./v2-play-controller";

export function V2ReceiptProvenance({ receipt }: { receipt: V2Receipt }) {
    const play = receipt.play;
    if (!play) return <p>Play provenance was not recorded for this receipt.</p>;

    const interpretation = play.interpretation;
    const boundedSelection =
        interpretation === "model_selected" ||
        interpretation === "grounded_fallback";
    const profile = play.profile;
    const profileId =
        profile &&
        typeof profile === "object" &&
        "id" in profile &&
        typeof profile.id === "string"
            ? profile.id
            : "Not recorded";
    const narration = boundedSelection
        ? play.fallback === true
            ? "Authored reply fallback"
            : "Authored wording"
        : play.fallback === true
          ? "Mechanical fallback narration"
          : play.fallback === false
            ? "No mechanical narration fallback recorded"
            : "Not recorded";
    const selection =
        interpretation === "model_selected"
            ? "Model selected the accepted action or reply"
            : interpretation === "grounded_fallback"
              ? "Grounded fallback selected the accepted action or reply"
              : "No bounded selection recorded";

    return (
        <dl className="trace-provenance">
            <div>
                <dt>Narration source</dt>
                <dd>{narration}</dd>
            </div>
            <div>
                <dt>Bounded interpretation</dt>
                <dd>{selection}</dd>
            </div>
            <div>
                <dt>Recorded repairs</dt>
                <dd>
                    {typeof play.repairs === "number" ? play.repairs : "Not recorded"}
                </dd>
            </div>
            <div>
                <dt>Recorded inference profile</dt>
                <dd>{profileId}</dd>
            </div>
        </dl>
    );
}
