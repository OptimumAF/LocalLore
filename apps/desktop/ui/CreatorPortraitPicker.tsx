import { useId, useState } from "react";
import { usesNativePortraitPicker } from "./creator-portrait";
import { cast } from "./shell-catalog";

export function CreatorPortraitPicker({
    portrait,
    onPick,
    onChange,
}: {
    portrait?: string;
    onPick: (file?: File) => void;
    onChange: (portrait?: string) => void;
}) {
    const [showArtwork, setShowArtwork] = useState(false);
    const native = usesNativePortraitPicker();
    const labelId = useId();

    return (
        <div className="creator-media-picker">
            <span id={labelId}>Portrait</span>
            <div className="creator-media-actions">
                {native ? (
                    <button
                        type="button"
                        className="creator-button"
                        onClick={() => onPick()}
                    >
                        Choose image
                    </button>
                ) : (
                    <input
                        type="file"
                        aria-labelledby={labelId}
                        accept=".jpg,.jpeg,.png,.webp,image/jpeg,image/png,image/webp"
                        onChange={(event) => {
                            const file = event.currentTarget.files?.[0];
                            event.currentTarget.value = "";
                            if (file) onPick(file);
                        }}
                    />
                )}
                <button
                    type="button"
                    className="creator-button"
                    aria-expanded={showArtwork}
                    onClick={() => setShowArtwork(!showArtwork)}
                >
                    LocalLore artwork
                </button>
                {portrait && (
                    <button
                        type="button"
                        className="creator-button"
                        onClick={() => onChange()}
                    >
                        Remove portrait
                    </button>
                )}
            </div>
            {showArtwork && (
                <div
                    className="creator-media-art"
                    aria-label="LocalLore artwork"
                    role="group"
                >
                    {cast.map(({ id, name, portrait: image }) => (
                        <button
                            key={id}
                            type="button"
                            className="creator-button"
                            aria-pressed={portrait === image}
                            onClick={() => onChange(image)}
                        >
                            <img src={image} alt="" />
                            {name}
                        </button>
                    ))}
                </div>
            )}
        </div>
    );
}
