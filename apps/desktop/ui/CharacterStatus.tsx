import { CreatorSource } from "./AuthoredStoryRecord";
import type { CreatorHistory } from "./creator-play";
import type { CharacterAdvancement } from "./creator-play-effects";

export function CharacterStatus({
    history,
    advancement,
    onOpenExchange,
}: {
    history: CreatorHistory;
    advancement: CharacterAdvancement;
    onOpenExchange: (boundary: number) => void;
}) {
    const stats = history.creator?.stats ?? [];
    const assignment = history.creator?.follow_on;
    const watch = history.creator?.watch;
    const effort = stats.find((stat) => stat.id === advancement.effort_stat);
    const progress = advancement.xp % advancement.xp_per_level;
    const link = (source: number | undefined, context: string, label?: string) => (
        <CreatorSource
            history={history}
            source={source}
            label={label}
            context={context}
            onOpen={onOpenExchange}
        />
    );
    return (
        <div className="character-status">
            <section className="sheet-section">
                <h3>Character level {advancement.level}</h3>
                <progress
                    aria-label={`Experience toward level ${advancement.level + 1}`}
                    value={progress}
                    max={advancement.xp_per_level}
                />
                <p>
                    {progress} / {advancement.xp_per_level} XP toward level{" "}
                    {advancement.level + 1} · {advancement.xp} XP earned
                </p>
                {advancement.last_change && (
                    <p>
                        <strong>Last change</strong>
                        <br />
                        {advancement.last_change}{" "}
                        {link(advancement.last_source, `Last change. ${advancement.last_change}`)}
                    </p>
                )}
            </section>
            {watch && (
                <section className="sheet-section">
                    <h3>{watch.name}</h3>
                    <p>
                        {watch.responsibility}{" "}
                        {link(watch.responsibility_source, `${watch.name} · Responsibility. ${watch.responsibility}`)}
                    </p>
                    {watch.terms && (
                        <p>
                            Revised terms · {watch.terms}{" "}
                            {link(watch.terms_source, `${watch.name} · Revised terms. ${watch.terms}`)}
                        </p>
                    )}
                    <p>
                        {watch.prior_condition}{" "}
                        {link(watch.finding_source, `${watch.name} · Prior condition. ${watch.prior_condition}`)}
                    </p>
                    {assignment && <p>{assignment.holder} holds the {assignment.object}.</p>}
                    <p>
                        {watch.authority} can authorize a change.{" "}
                        {link(watch.approval_source, `${watch.name} · Approval authority: ${watch.authority}`)}
                    </p>
                    {watch.proposed && (
                        <p>
                            Your proposal · {watch.proposed}{" "}
                            {link(watch.proposal_source, `${watch.name} · Proposal. ${watch.proposed}`)}
                        </p>
                    )}
                    {watch.required_reader && !watch.check_source && (
                        <p>
                            Waiting for {watch.required_reader} to read the proposal.{" "}
                            {link(watch.terms_source, `${watch.name} · Waiting for ${watch.required_reader}`)}
                        </p>
                    )}
                    {watch.check_source && (
                        <p>
                            Independent check by {watch.checked_by ?? watch.worker}{" "}
                            {link(watch.check_source, `${watch.name} · Independent check by ${watch.checked_by ?? watch.worker}`)}
                        </p>
                    )}
                    {watch.outcome ? (
                        <p>
                            {watch.outcome}{" "}
                            {link(watch.source, `${watch.name} · Outcome. ${watch.outcome}`)}
                        </p>
                    ) : (
                        <p>
                            {watch.next}{" "}
                            {link(watch.source, `${watch.name} · Next step. ${watch.next}`)}
                        </p>
                    )}
                </section>
            )}
            {assignment && !watch && (
                <section className="sheet-section">
                    <h3>{assignment.name}</h3>
                    <dl className="character-stats">
                        <div>
                            <dt>Holding the {assignment.object}</dt>
                            <dd>{assignment.holder}</dd>
                        </div>
                    </dl>
                    {assignment.obligation && (
                        <p>
                            {assignment.obligation}{" "}
                            {link(assignment.terms_source, `${assignment.name} · Obligation. ${assignment.obligation}`)}
                        </p>
                    )}
                    {assignment.history_source && (
                        <p>
                            What {assignment.keeper} remembers{" "}
                            {link(assignment.history_source, `${assignment.name} · What ${assignment.keeper} remembers`)}
                        </p>
                    )}
                    {assignment.finding && (
                        <p>
                            {assignment.finding}{" "}
                            {link(assignment.finding_source, `${assignment.name} · Finding. ${assignment.finding}`)}
                        </p>
                    )}
                    <p>
                        {assignment.next}{" "}
                        {link(assignment.source, assignment.name, "Latest assignment record")}
                    </p>
                </section>
            )}
            {!!stats.length && (
                <section className="sheet-section">
                    <h3>Stats</h3>
                    <dl className="character-stats">
                        {stats.map((stat) => (
                            <div key={stat.id}>
                                <dt>{stat.name}</dt>
                                <dd>
                                    {stat.value}
                                    {stat.unit && ` ${stat.unit}`}{" "}
                                    {link(stat.source, `Character stat: ${stat.name}`)}
                                </dd>
                            </div>
                        ))}
                    </dl>
                </section>
            )}
            <section className="sheet-section">
                <h3>{advancement.ability}</h3>
                {advancement.assessment_source && (
                    <p>
                        <strong>{advancement.assessment}</strong> · Complete{" "}
                        {link(advancement.assessment_source, advancement.assessment, "View assessment")}
                    </p>
                )}
                {advancement.rank ? (
                    <p>
                        <strong>Skill rank {advancement.rank}</strong> · Learned
                        from {advancement.instructor}
                    </p>
                ) : advancement.assessment_source ? (
                    <p>
                        Training is available with {advancement.instructor}.
                    </p>
                ) : (
                    <p>
                        Training{advancement.instructor && ` with ${advancement.instructor}`} opens after{" "}
                        {advancement.assessment}.
                    </p>
                )}
                {effort && (
                    <p>
                        Each use costs 1 {effort.name}. You have {effort.value}.
                    </p>
                )}
                {advancement.performance_source ? (
                    <p>
                        Demonstrated at {advancement.assignment_place}.{" "}
                        {link(advancement.performance_source, advancement.ability, "View assignment")}
                    </p>
                ) : advancement.training_source ? (
                    <p>Assignment location · {advancement.assignment_place}</p>
                ) : null}
            </section>
            {/* The invitation text is present at enrollment but is only offered in the lesson. */}
            {advancement.training_source && (
                <section className="sheet-section">
                    <h3>Invitation from {advancement.instructor}</h3>
                    <p>
                        {advancement.invitation}{" "}
                        {link(advancement.training_source, advancement.ability, "View lesson and invitation")}
                    </p>
                    <p>
                        {advancement.invitation_answer
                            ? <>You {advancement.invitation_answer}.{" "}
                                {link(advancement.invitation_source, advancement.invitation, "View answer")}</>
                            : "Awaiting your answer"}
                    </p>
                </section>
            )}
        </div>
    );
}
