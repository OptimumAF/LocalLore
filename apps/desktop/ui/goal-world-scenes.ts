import type { PlayerGoal } from "./model";
import { normalizeGoalWords } from "./goal-world-intent";

type SceneBeat = {
    label: string;
    detail?: string;
    aliases?: RegExp;
    scene: string;
    note: string;
};

export const goalBeats = {
    "personal-check-watch-list": {
        label: "Check the watch roster by Mira’s bench",
        detail: "Look for a watch that still needs someone to cover it.",
        aliases:
            /^(?:(?:check|read|look at|inspect|study|examine) (?:the )?(?:watch roster|watch list|roster))$/,
        scene: 'You spread the watch roster flat on the bench. There is a blank against the far rail, where the wind catches a watcher coming round the steps. Mira leaves the slate beside you. "There’s the gap. What you do with that is up to you."',
        note: "Checked the rosters and found an uncovered post on the far rail.",
    },
    "personal-check-waterline": {
        label: "Test the lower rail at the waterline",
        detail: "Check which sections can take the weight of someone handling the ferry line.",
        aliases:
            /^(?:(?:test|check|inspect|examine|survey|look at) (?:the )?(?:lower rail|waterline|lower boards|pier rail)(?: at (?:the )?waterline)?)$/,
        scene: "You brace a boot against the lowest dry board and lean on the rail. The middle post holds. The last one shifts towards the water. Oren tests it after you, chalks the board, and guides the line around the sound post.",
        note: "Found a loose post at the waterline. Oren moved the ferry line to the sound rail.",
    },
    "personal-check-brace": {
        label: "Test the seaward tower brace",
        detail: "Find out what shifts when the tower takes a gust.",
        aliases:
            /^(?:(?:test|check|inspect|examine|survey|look at) (?:the )?(?:seaward )?(?:tower )?brace)$/,
        scene: 'You press one hand to the timber and wait through two gusts. The brace shifts on the second. Sable wedges a chalk mark across the seam so the next keeper can see if it moves. "That’s something we can check again."',
        note: "Tested the seaward brace and marked its movement for the next watch.",
    },
    "personal-check-well-lining": {
        label: "Examine the worn lining of the dry well",
        detail: "Find where the stone has moved and where a keeper could work safely.",
        aliases:
            /^(?:(?:test|check|inspect|examine|survey|look at) (?:the )?(?:worn )?(?:lining|(?:dry )?well lining|lining of the (?:dry )?well))$/,
        scene: "You lower a weight on the end of the loose rope. It stops against a stone just below the rim, where the lining bows in. You set the rope clear of the stone and take note of the solid footing on the far side.",
        note: "Checked the dry well and found where a keeper could safely reach the lining.",
    },
    "personal-report": {
        label: "Report what you found",
        detail: "Return to your chosen person or place and account for what you did.",
        aliases:
            /^(?:(?:report|explain|share|tell (?:mira|sable|oren)) (?:back |on )?(?:what (?:i|you|we) (?:found|did|saw|learned)|(?:my|your|our|the) progress)|(?:report back|check in))$/,
        scene: "You stop where you said you would return and recall the work that brought you here. There is a specific step you can account for now. You decide what it means for the purpose you wrote down.",
        note: "Returned to the chosen person or place to account for the work.",
    },
    "ask-oren-passage": {
        label: "Ask Oren who still needs passage",
        detail: "Find out who is waiting and what the shore crew can do.",
        aliases:
            /^(?:ask|talk to|speak (?:to|with)) oren(?: about (?:the )?(?:ferry|crossing|passage|people|route))?$|^who still needs (?:passage|a way across)$/,
        scene: 'Oren puts the end of a wet line into a cleat. "Two net menders and the people from the east steps are waiting. The outer channel is too rough. If we can use the inner channel, I can take them from here." He points down to the shore lamp box.',
        note: "Oren counted the people still waiting and suggested the inner channel.",
    },
    "inspect-inner-channel": {
        label: "Inspect the inner channel",
        detail: "Check where the ferry can pass and where Oren will need help.",
        aliases:
            /^(?:inspect|examine|check|study|look at|survey) (?:the )?(?:inner )?channel$/,
        scene: 'You lean over the lower rail. A crosscurrent lifts the ferry line against the pilings. Oren points out a stretch of calmer water inside the shoal. "I can handle the landing if you can guide me there or hold the line when I come in."',
        note: "Found a usable path inside the shoal and the place that needs a steady line.",
    },
    "secure-pier-passage": {
        label: "Help Oren make the crossing",
        detail: "Put the inner-channel plan to work from the pier.",
        aliases:
            /^(?:help oren(?: with (?:the )?crossing| make (?:the )?crossing)?|(?:guide|bring) (?:in )?(?:the )?ferry (?:in |through )?(?:from (?:the )?pier|through (?:the )?channel)|(?:secure|arrange|open) (?:the )?(?:pier passage|inner channel route))$/,
        scene: 'You guide Oren inside the tide posts. The ferry comes in level against the lower steps, and the waiting passengers step safely onto the boards at the far landing. Before Oren casts off again, one of the net menders passes him a coil of dry line from the landing shed. "Use it where the harbor needs it," she says.',
        note: "Guided a crossing through the inner channel. Oren has dry line from the far landing.",
    },
    "ask-sable-passage": {
        label: "Ask Sable about a route from the tower",
        detail: "Find out which way the ferry could come if the tower can guide it.",
        aliases:
            /^(?:ask|talk to|speak (?:to|with)) sable(?: about (?:the )?(?:ferry|crossing|passage|people|route))?$/,
        scene: 'Sable moves away from the window so you can see the tall and short tide posts in line. "The high channel is clear beyond those two. Oren would use it if I could hold a light steady here. The east steps still have people waiting."',
        note: "Sable identified the high channel and the tower signal it depends on.",
    },
    "secure-tower-passage": {
        label: "Guide the crossing from the tower",
        detail: "Use a known tower route to guide the ferry beyond the shoal.",
        aliases:
            /^(?:(?:guide|signal) (?:the )?(?:crossing|ferry) from (?:the )?tower|(?:take|use|secure|open) (?:the )?(?:high channel|tower route|tower passage))$/,
        scene: 'Sable steadies the lamp as you keep the high channel in view. Below, Oren points his bow between the posts and lands everyone at the far steps. The people there send a coil of dry ferry line back with him. Sable watches it go into the boat. "That will hold a brace when this wind turns."',
        note: "Guided a crossing from the tower. Oren brought back a coil of dry line.",
    },
    "ask-sable-tower": {
        label: "Ask Sable what needs fixing",
        detail: "Get the keeper’s view before working on the tower.",
        aliases:
            /^(?:ask|talk to|speak (?:to|with)) sable(?: about (?:the )?(?:tower|braces|lens|beacon|damage|repairs?))?$|^ask sable what needs (?:fixing|repair)$/,
        scene: 'Sable pushes on the tower frame. A wooden wedge rattles in its socket. "The collar is only part of it. The seaward brace has started to walk. I can take the weight while you work out what fits in there."',
        note: "Sable offered to steady the frame and showed where the seaward brace comes loose.",
    },
    "inspect-tower-braces": {
        label: "Inspect the tower braces",
        detail: "See what will keep the frame steady for the next watch.",
        aliases:
            /^(?:inspect|examine|check|study|look at|survey) (?:the )?(?:tower|frame|braces?|support|damage)$/,
        scene: "Salt has whitened the old lashings on the seaward brace. You press a thumb against the loose collar and feel it slide. The frame could hold if the collar were set properly or if the brace had a reliable line around its cleat.",
        note: "Found a slipping brace and two ways of holding it steady.",
    },
    "secure-tower": {
        label: "Set the tower brace with Sable",
        detail: "Work the collar into place while Sable takes the weight.",
        aliases:
            /^(?:repair|fix|secure|brace|reinforce|stabilize) (?:the )?(?:tower|tower braces?|braces?|frame)(?: with sable)?$|^set (?:the )?(?:tower )?brace(?: with sable)?$/,
        scene: "Sable leans into the timber. You turn the worn collar until its edge seats in the groove. When she eases her shoulder away, the brace holds. Sable lights a small watch lamp on the sill and pushes the shutter open with one finger.",
        note: "Set the tower brace in its groove. Sable can safely raise a watch light.",
    },
    "borrow-ferry-line": {
        label: "Ask Oren for the ferry line",
        detail: "The people you helped across brought the coil back from the landing.",
        aliases:
            /^(?:ask oren for|borrow|collect|pick up|take|get|fetch) (?:the |a )?(?:ferry line|dry line|coil|rope)(?: from oren)?$/,
        scene: 'Oren lifts a dry coil out from under a tarp. "This came back with me after you got those people across. Tell Sable to loop it around the old cleat twice." He hands it over and tells you which stair is out of the wind.',
        note: "Oren lent the line made available by the crossing you helped secure.",
    },
    "secure-tower-with-ferry-line": {
        label: "Lash the tower braces with the ferry line",
        detail: "Use your coil of dry line to secure the seaward brace.",
        aliases:
            /^(?:tie|lash|secure|repair|fix|brace) (?:the )?(?:tower|tower braces?|braces?|frame) with (?:the )?(?:ferry line|line|rope)$|^use (?:the )?(?:ferry line|line|rope)$/,
        scene: 'You pass the new line through the old cleat twice. Sable pulls in the slack, and you keep the brace aligned until the line takes the weight. The stair no longer shakes when she crosses to the window. "It holds," she says, and raises the watch lamp.',
        note: "Secured the tower brace with a coil of dry ferry line.",
    },
    "recover-tideglass": {
        label: "Lift the third stone and recover the tideglass",
        detail: "Follow the keeper’s mark you found inside the well.",
        aliases:
            /^(?:find|take|recover|retrieve|lift|look under|check under|search under|pry up) (?:the )?(?:tideglass|tide glass|third stone)(?: (?:and|for) (?:recover )?(?:the )?tideglass)?$/,
        scene: "The third stone shifts just enough to take your fingers. A broad blue shard lies behind it, wrapped in dry sailcloth. One edge has been filed to fit an old lantern collar. You bring the tideglass up into the light and leave the keeper’s mark where you found it.",
        note: "Recovered the tideglass from under the third stone of the dry well.",
    },
    "teach-beacon": {
        label: "Teach the beacon technique",
        detail: "Show how the final catch feels and when the pulse belongs.",
        aliases:
            /^(?:teach|show|demonstrate|rehearse|practice|pass on) (?:mira |sable |(?:the )?keepers? )?(?:the )?(?:beacon technique|beacon signal|beacon|lens technique|tower signal)(?: with (?:mira|sable|(?:the )?keepers?))?$/,
        scene: "You use the unlit collar to show where the last notch gives. A light touch is enough to find it. The second time through, your pupil keeps a hand on the collar and calls the catch without your help.",
        note: "Passed on the beacon technique through a rehearsal with the unlit collar.",
    },
    "teach-shore-signal": {
        label: "Teach the shore signal",
        detail: "Practice the height and spacing of the two low flashes.",
        aliases:
            /^(?:teach|show|demonstrate|rehearse|practice|pass on) (?:mira |oren |(?:the )?keepers? )?(?:the )?(?:shore signal|ferry signal|two flashes|lamp code)(?: with (?:mira|oren|(?:the )?keepers?))?$/,
        scene: "You close the little practice shutter and mark the gap between two flashes with a tap. Your pupil tries it high, then low enough to reflect from the water. On the next try, the two signals are clear from the far end of the planks.",
        note: "Practiced the shore signal and handed the shutter over for two clear flashes.",
    },
    "ask-mira": {
        label: "Speak with Mira about your question",
        aliases:
            /^(?:ask|talk to|speak (?:to|with)|consult) mira(?: about .+)?$/,
        scene: 'Mira sets down her cup and listens to the whole question. "I keep an eye on the quay and the old tower. Ask me about the lens or take your question down to someone who can see the channel."',
        note: "Spoke with Mira at the quay.",
    },
    "ask-sable": {
        label: "Speak with Sable about your question",
        aliases:
            /^(?:ask|talk to|speak (?:to|with)|consult) sable(?: about .+)?$/,
        scene: 'Sable eases a shutter open. "The tower gives me a long view. I can tell you what the tide posts are doing and where the frame is giving way. What I can see ends at the shoal."',
        note: "Spoke with Sable at the tower.",
    },
    "ask-oren": {
        label: "Speak with Oren about your question",
        aliases:
            /^(?:ask|talk to|speak (?:to|with)|consult) oren(?: about .+)?$/,
        scene: 'Oren rests his hand against the rail. "I can show you the boards, the channel and the shore lamp. Take a walk along the pier and tell me which part you want to see."',
        note: "Spoke with Oren at the pier.",
    },
    "ask-nell": {
        label: "Ask Nell your question",
        aliases:
            /^(?:ask|talk to|speak (?:to|with)|consult) nell(?: about .+)?$/,
        scene: 'Nell sets her coil of line on the step between you. "I keep this landing. I can tell you what I have seen from these steps, and we can look together if there is more to check."',
        note: "Asked Nell a question at Bellwake's landing.",
    },
} satisfies Record<string, SceneBeat>;

export type GoalBeatId = keyof typeof goalBeats;

export function sceneForBeat(id: GoalBeatId, goal: PlayerGoal): string {
    if (id === "personal-report" && goal.family === "personal") {
        if (goal.target === "mira")
            return 'Mira listens from the bench. "Tell me exactly what you did and what you saw change." When you finish she sets the watch cup down between you. "That’s something we can both point to. Only you can say whether it answers what you came here to do."';
        if (goal.target === "oren")
            return 'Oren rests the line on the cleat while you account for what you tried. "A thing you did for real is worth remembering. Whether that’s enough for what you set out to do is for you to say."';
        if (goal.target === "sable")
            return 'Sable waits while you account for the work. She runs a thumb over the edge of the cleat. "Give a thing you actually tried its proper weight. You decide what to do with it now."';
    }
    if (goal.family === "inquiry") {
        const question = normalizeGoalWords(goal.text);
        if (
            id === "ask-mira" &&
            /\b(?:lens|beacon|tower|light)\b/.test(question)
        ) {
            return 'Mira draws three marks in the dust on the crate. "The tower keepers always buried a spare near their repair mark. Find the cuts inside the dry well. Sable can tell you where the frame catches."';
        }
        if (id === "ask-oren" && /\b(?:key|box|lamp|shore)\b/.test(question)) {
            return 'Oren taps the brass lock with a knuckle. "This is where I keep the shore lamp. The code is on the bottom of the tin. Two low flashes tell a boat where to go."';
        }
        if (
            id === "ask-sable" &&
            /\b(?:fog|wind|tide|shoal)\b/.test(question)
        ) {
            return 'Sable lets you stand beside the open window. "Watch the foam at the outer post. The wind sets against the tide there. On the other side of the shoal it is almost still."';
        }
    }
    if (id === "teach-beacon" && goal.target === "mira") {
        return 'Mira closes her eyes while you guide her fingers to the final notch. "I’m used to looking down at it. This will work in the dark." She resets the collar and finds the catch again on her own.';
    }
    if (id === "teach-shore-signal" && goal.target === "oren") {
        return 'You show Oren the lower stance you used to carry the flashes to the ferry. He braces an elbow on the rail and tries twice. "I taught you the count. I hadn’t thought to work from below the rail."';
    }
    if (goal.family === "passage" && goal.target !== "people") {
        const remarks: Partial<Record<GoalBeatId, string>> = {
            "ask-oren-passage":
                "Oren takes note of the person you’re helping and offers a place aboard once the channel is clear.",
            "ask-sable-passage":
                "Sable agrees to signal the ferry crew when there is a place aboard for the person you named.",
            "secure-pier-passage":
                "The place you arranged is kept clear through the crossing.",
            "secure-tower-passage":
                "From the tower you can see Oren keep the place you arranged clear through the crossing.",
        };
        if (remarks[id]) return `${goalBeats[id].scene} ${remarks[id]}`;
    }
    return goalBeats[id].scene;
}
