"""Fictional evidence for the voluntary check-in counting rules."""

from collections import Counter
from dataclasses import dataclass
from typing import Literal
import unittest


Source = Literal["observed", "self-reported"]


@dataclass(frozen=True)
class FirstReply:
    # A fictional person key after private deduplication. None is unresolved.
    person: str | None
    day: int
    source: Source
    outside_player: bool = True
    own_action_replied: bool = True


@dataclass(frozen=True)
class LaterPlay:
    person: str
    day: int
    source: Source
    voluntary: bool = True
    before_reminder: bool | None = True
    own_action: bool = True


@dataclass(frozen=True)
class Outcome:
    first_source: Source
    window_complete: bool
    return_status: Literal["returned", "no return", "unknown", "incomplete"]
    return_source: Source | None = None


def count_fictional_round(
    first_replies,
    *,
    today,
    later_plays=(),
    no_return_reports=(),
    withdrawn=(),
):
    first_by_person = {}
    for reply in sorted(
        first_replies, key=lambda entry: (entry.day, entry.source != "observed")
    ):
        if (
            reply.person
            and reply.person not in withdrawn
            and reply.day <= today
            and reply.outside_player
            and reply.own_action_replied
        ):
            first_by_person.setdefault(reply.person, reply)

    results = {}
    for person, first in first_by_person.items():
        last_day = first.day + 7
        complete = today > last_day
        returns = [
            entry
            for entry in later_plays
            if entry.person == person
            and first.day < entry.day <= min(last_day, today)
            and entry.voluntary
            and entry.before_reminder is True
            and entry.own_action
        ]
        if returns:
            first_return = min(
                returns, key=lambda entry: (entry.day, entry.source != "observed")
            )
            results[person] = Outcome(
                first.source, complete, "returned", first_return.source
            )
        elif not complete:
            results[person] = Outcome(first.source, False, "incomplete")
        elif any(
            reporter == person and last_day < day <= today
            for reporter, day in no_return_reports
        ):
            results[person] = Outcome(first.source, True, "no return")
        else:
            results[person] = Outcome(first.source, True, "unknown")
    return results


class VoluntaryCheckInExamples(unittest.TestCase):
    def test_confirmed_duplicate_is_one_person_with_observed_evidence(self):
        result = count_fictional_round(
            [
                FirstReply("acorn", 0, "self-reported"),
                FirstReply("acorn", 0, "observed"),
                FirstReply("acorn", 2, "self-reported"),
            ],
            today=3,
        )
        self.assertEqual(result, {"acorn": Outcome("observed", False, "incomplete")})

    def test_skipped_unconfirmed_unresolved_owner_and_bot_are_excluded(self):
        result = count_fictional_round(
            [
                FirstReply("skipped", 0, "self-reported", own_action_replied=False),
                FirstReply("download", 0, "self-reported", own_action_replied=False),
                FirstReply(None, 0, "self-reported"),
                FirstReply("operator", 0, "observed", outside_player=False),
                FirstReply("bot", 0, "observed", outside_player=False),
            ],
            today=9,
        )
        self.assertEqual(result, {})

    def test_day_seven_counts_even_while_the_window_is_open(self):
        result = count_fictional_round(
            [FirstReply("birch", 1, "observed")],
            today=8,
            later_plays=[LaterPlay("birch", 8, "self-reported")],
        )
        self.assertEqual(
            result, {"birch": Outcome("observed", False, "returned", "self-reported")}
        )

    def test_scheduled_same_day_post_reminder_and_passive_sessions_do_not_count(self):
        result = count_fictional_round(
            [FirstReply("cedar", 0, "observed")],
            today=9,
            later_plays=[
                LaterPlay("cedar", 0, "observed"),
                LaterPlay("cedar", 2, "observed", voluntary=False),
                LaterPlay("cedar", 3, "observed", before_reminder=False),
                LaterPlay("cedar", 4, "self-reported", before_reminder=None),
                LaterPlay("cedar", 5, "observed", own_action=False),
            ],
            no_return_reports=[("cedar", 9)],
        )
        self.assertEqual(result, {"cedar": Outcome("observed", True, "no return")})

    def test_day_eight_is_outside_window_and_unanswered_is_unknown(self):
        result = count_fictional_round(
            [FirstReply("dogwood", 0, "self-reported")],
            today=8,
            later_plays=[LaterPlay("dogwood", 8, "observed")],
            no_return_reports=[("dogwood", 7)],
        )
        self.assertEqual(result, {"dogwood": Outcome("self-reported", True, "unknown")})

    def test_withdrawal_excludes_both_sources_and_all_returns(self):
        result = count_fictional_round(
            [FirstReply("elm", 0, "observed"), FirstReply("elm", 0, "self-reported")],
            today=9,
            later_plays=[LaterPlay("elm", 3, "observed")],
            withdrawn={"elm"},
        )
        self.assertEqual(result, {})

    def test_weekly_example_distinguishes_complete_and_unknown(self):
        result = count_fictional_round(
            [
                FirstReply("fir", 0, "observed"),
                FirstReply("ginkgo", 1, "observed"),
                FirstReply("hazel", 1, "self-reported"),
                FirstReply("ivy", 4, "self-reported"),
            ],
            today=9,
            later_plays=[LaterPlay("fir", 7, "self-reported")],
            no_return_reports=[("ginkgo", 9)],
        )
        self.assertEqual(
            Counter(row.return_status for row in result.values()),
            {"returned": 1, "no return": 1, "unknown": 1, "incomplete": 1},
        )
        self.assertEqual(sum(row.window_complete for row in result.values()), 3)


if __name__ == "__main__":
    unittest.main()
