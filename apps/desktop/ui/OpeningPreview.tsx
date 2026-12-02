import { useId } from "react";
import type { CreatorSceneImage } from "./creator-library";
import type { CreatorAlternateOpening } from "./creator-rules";

function OpeningExcerpt({
    text,
    image,
}: {
    text: string;
    image?: CreatorSceneImage;
}) {
    return (
        <div className="opening-excerpt">
            {image && <img src={image.src} alt={image.label} />}
            {text && <p>{text}</p>}
        </div>
    );
}

export function OpeningPreview({
    text,
    alternatives,
    images,
    selected,
    onSelect,
    disabled,
}: {
    text: string;
    alternatives: readonly CreatorAlternateOpening[];
    images?: CreatorSceneImage[];
    selected: string;
    onSelect: (key: string) => void;
    disabled?: boolean;
}) {
    const group = useId();
    const chosen = alternatives.find(({ id }) => id === selected);
    return (
        <div className="opening-preview">
            {alternatives.length > 0 && (
                <fieldset className="opening-choices" disabled={disabled}>
                    <legend>Choose an opening</legend>
                    <div>
                        {[
                            { id: "", title: "Default opening" },
                            ...alternatives,
                        ].map(({ id, title }) => (
                            <label key={id}>
                                <input
                                    type="radio"
                                    name={group}
                                    value={id}
                                    checked={id === (chosen?.id ?? "")}
                                    onChange={() => onSelect(id)}
                                />
                                <span>{title}</span>
                            </label>
                        ))}
                    </div>
                </fieldset>
            )}
            <OpeningExcerpt
                text={chosen?.opening ?? text}
                image={images?.find(({ id }) => id === chosen?.image_id)}
            />
        </div>
    );
}
