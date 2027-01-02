# How to add something to this game

Read this before adding a screen, a choice or a line of text a player sees. It is drawn from about
25 screens of the original, run and looked at, and from `L2.eng`. What it says the original
shows is `[V]`, seen there or read from the source it names; why the original does it is our reading
`[I]`. Approved by the maintainer (`decisions.md` C450). Quotes give their `L2.eng` group and index.

The original keeps one promise: you are a lord with a realm, and the screen shows you your realm.
Most of our mistakes come from starting with a feature and asking what text it needs.

## Before you add a screen, a choice or a line

1. **Should it be there at all?** Check whether the original has it, and what it gives the player
   if not. Ask this again when someone objects to how a thing looks, before restyling it. We
   restyled the mark for choosing with the arrow keys three times, and the original has no
   such keys (`App_WndProc`, `0x004B29BE`).
2. **What is the lord deciding?** If the new thing changes no decision, leave it out. The designer
   dropped sheep from Lords 1 for that reason (manual, page 123).
3. **Which original screen is closest?** Start from that one. Everything you add to it needs a reason.
4. **Can a picture and a number say it?** Use the picture the game already has. A heart is
   happiness on every screen.
5. **If it needs words, who is speaking?** A panel, a person, or the computer (4 below).
6. **Does the original already have the words?** Use them (`CLAUDE.md` rule 6).
7. **Take words out until it stops making sense, then put the last one back.** Compare it with the
   original screen, and a new menu entry with the longest original one beside it. Short, but still a
   sentence: "You can change this later in the Options menu.", not "Change it later: Options,
   Enhanced." No label and colon, and no list, where a person would say a sentence.

## What the original does

**1. One glance first, detail a click away.** The side panel runs a county with a handful of
pictures and numbers. Click a number for its report, or the town to move people by hand. A county
you don't own shows a grey castle and its name, and doesn't say why there is nothing to see.

**2. A control shows what it will do before you let go.** Beside the tax rate is what it does to
happiness. Beside the army slider, *"Happiness stays"* (69/12) and the number.

**3. Time is seasons, and a report is a story.** Last season, what changed it, this season. No
county panel says "turn": that is the End turn button, its tooltip, the Help menu, and the help and
tip scrolls.

**4. Three voices, never mixed.**
- **Panels label.** *"Births"* (73/2) +63. Few sentences, no advice.
- **People talk.** News, threats and warnings come from someone: the Baron, your captains, your
  dairy maids. They call you "my Lord" and have opinions. News comes one letter at a time, and
  chance events wait until you look at that county.
- **The computer is plain.** When the subject is the computer, the game says so, with no "my Lord".

**5. A question is the action and a question mark.** *"Disband army?"* (10/6), *"Lift the siege?"*
(10/13). Two and a half words on average, a thumb up and a thumb down. No "are you sure".

**6. The chosen thing gets something put on it.** A crown over your shield, an arrow over the
castle, a frame round the face. Several actions are a list, one short line and an arrow each.

**A menu entry opens something; an arrow in a box changes the value beside it.** A row that opens a
page must not look like one that swaps a value: make it a menu entry. The original breaks this once,
with *"Start game help"* (45/3), which has no value beside its arrow.

**7. "No" comes with a reason, from inside the world.** About three words of heading, then one or
two sentences: what stops you, and often what to do instead. It may be funny: *"We have no rights
of sovereignty in this county, my Lord. As yet!"* (112/1).

**8. Teach once, then get out of the way.** The explanation comes on its own scroll the first time,
and can be turned off. The options screen behind that scroll is only names and Yes or No. Anything on the map
explains itself on a right click, even the sea.

**9. Numbers for what you count, words for how things are.** Cows, crowns and men are numbers.
Health is a word, from *"Diseased"* (20/0) up. A word that needs explaining carries its effect:
*"Good fertility - crops are boosted."* (22/4).

**10. The material tells you where you are.** Grey stone is outside the game. In a game, a torn
sheet is mostly a report, and a rolled scroll mostly brings you something: a letter, a question, an
order to give. The armoury and the castle builder are rooms you walk into.

**The stone has a carved rim, and nothing goes up against it.** Measure every gap from the inside of
the rim, 16 pixels in from the corner `Ui_DrawBox` (`0x00409397`) is given: as much above the first
line as below the last, as much left as right, and even gaps between the parts. The same goes for a
panel cut into the stone.

**Words cut into stone are embossed.** The stone's spots are as big as small letters, so a long list in
small type goes on parchment, where flat letters can be read (C477).

## Check the spacing of every picture

Do this whenever you draw a box or review a picture of one. Measure in pixels of the game, from the
visible letters and from the inside of the stone's rim or the scroll's roll.

1. The gap above the first thing matches the gap below the last, and left matches right.
2. A heading is closer to what it belongs to than to the edge above it.
3. Gaps between parts of the same kind are equal, and no gap is a hole.
4. The longest text that can appear still keeps the side gaps.

Hand the numbers over with the picture. If the original's own screen breaks one of these, keep the
original's spacing there and say so.

## Where we differ on purpose

The maintainer's decisions, which win over the original:
- Plain lettering for long lists and data. The old lettering is for headings and names.
- Never colour alone. The original often relies on red.
- No black border round a choice. Ours look pressed in.

## Two of our own screens

**A castle the store can pay for** (C440). The original's last line is *"0 Builders will take 100
Seasons"* (71/8). Ours first said "No builders until next season." The lord wants to know whether the
repair is happening, so it says "Repairs start next season."

**The bugs page** (C444) is the least like the original of anything we have: about 70 lines on one
scroll. It is a reference, opened on purpose and never needed while playing. *More info* on
*Classic or Enhanced* (C477) lists its bugs for reading. No other page copies its look.
