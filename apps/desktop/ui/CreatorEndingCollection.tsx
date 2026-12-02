import { earnedCreatorEndings, type CreatorTitle } from "./creator-library";

export function CreatorEndingCollection({ title }: { title: CreatorTitle }) {
    const total = title.creator_rules?.endings.length ?? 0;
    if (!total) return null;
    const earned = earnedCreatorEndings(title);
    return (
        <details className="shell-gallery shell-opening creator-ending-collection">
            <summary>
                Earned endings ({earned.length} of {total})
            </summary>
            {earned.length ? (
                <ul>
                    {earned.map(({ id, title, epilogue }) => (
                        <li key={id}>
                            <h3>{title}</h3>
                            <p>{epilogue}</p>
                        </li>
                    ))}
                </ul>
            ) : (
                <p>Endings you reach in this title will appear here.</p>
            )}
        </details>
    );
}
