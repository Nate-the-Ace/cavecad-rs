# Repairing a damaged cave

A cave file can be damaged by a failing disk, a sync that stopped halfway or a crash at the wrong moment. CaveCAD checks every cave it keeps, tells you when one is damaged, and repairs it with one button. The damaged file is kept as a backup, so nothing is thrown away.

## What CaveCAD does without being asked

You do not have to set any of this up.

- **The file repairs itself.** Every saved cave carries a little extra data that lets it rebuild damaged parts of itself. Small damage (a bad spot on a disk) is fixed as the file is read, and you are not interrupted. The Console says when it happened.
- **Earlier copies are kept.** Besides the newest save, CaveCAD keeps a copy from about ten minutes ago, one from yesterday, one from last week and one from last month. A save that turns out to be damaged never replaces a good copy.
- **Your newest changes are written twice.** Each change also goes into a small journal kept apart from the cave's file, so the last few minutes of work are not only in one place.
- **Kept caves are checked.** Each cave is checked after it is saved, and again every week while it rests.
- **You are reminded to keep a copy elsewhere.** All of the above lives in this browser. If its data is cleared or the computer is lost, only a copy somewhere else brings a cave back: a downloaded file, a project folder, or the CaveCAD server. A cave with none of these says so on its card and, now and then, when you open it.

Repair, below, is for damage too large for the file to fix by itself. It looks in all of these for you.

## How you find out

- In the Caves window a damaged cave carries a **DAMAGED** badge. CaveCAD checks kept caves in the background; you do not have to open them.
- Pick the cave. The small plan shows where the damage is: red for what the damaged changes belonged to, amber for what was changed after the damage began.

## The procedure

![A damaged cave in the Caves window, then one press of Repair and what it says](repair-start.mp4)

1. **Press Repair** on the damaged cave. That is the whole job. CaveCAD reads every change that still checks out, looks in the earlier copies and the journal it keeps of the cave for the ones that do not, and puts back each one it finds whole. A change found this way is exact: its check value matches.
2. **Read the summary.** It says what was wrong, how many changes were fine, how many were put back, and whether anything could not be saved. Most repairs end with "Nothing was lost".
3. **Press Done.** The repaired cave is open and has taken the damaged one's place in the Caves window, under the same name.

## When something could not be saved

The summary lists each change Repair could not get back. The cave works without them, and nothing has to be done now: the list stays on the cave's card in the Caves window (**Show**).

- **Type it in.** Where the lost value was a text or a number, a box is beside it. Type the value if you know it and press Save. It goes into the cave as a new edit of yours.
- **Add a copy from a file.** A backup, a file you sent someone, the cave on another computer: any CaveCAD file of this cave. What it holds whole is put back at once. This is the only way to get back a change that is gone from the file altogether.

![Typing a lost value in again](repair-decide.mp4)

## Help us make Repair better

The summary asks you to **Send report**. The report says what was wrong with the file and how each damaged change was dealt with, with the app's log. It holds numbers and kinds of setting only: no names, no values, nothing from your cave. **See it** shows the text first.

## The backup

The damaged original is kept under the repaired cave. On the cave's card in the Caves window: **Download** saves the damaged file, **Remove** deletes it when you are sure of the repaired cave. Repair looks in the backup when you add a copy later, so keep it until then.

## Details

**Details** in the Repair window opens the damaged stretch of the cave's history, one edit at a time, with a plan of the cave as it was at each. Most people never need it. It is where you can:

- see where each change came back from;
- **Accept as it reads** a damaged change whose remains look right (recorded as accepted, not proven), or **Leave it out**; these wait until you press **Put back into the cave**;
- **Go back to before the damage**: keep only the cave as it was before the first damaged or missing change. That is a state the cave was really in, with no holes, but every later edit is given up, sound or not. Use it when the changes after the damage cannot be trusted.

## What can go wrong

- **"Gone from the file".** Those changes are not in the damaged file at all. Only another copy can bring them back: add every copy you have.
- **"Too damaged to tell what it was".** Nothing of the change can be read, so there is nothing to type in. Another copy may still have it.
- **The file would not open at all.** CaveCAD reads the changes straight off the file's pages. If the summary says nothing was lost, the repaired cave is whole.

## Practise first

The sample **Damaged Cave Test** is there to learn this on. Open it from the Samples list: a cave appears in your list whose file has been damaged the way real failures damage one. A stretch of the part written last is overwritten with garbage, read back as zeros or never written at all, sometimes with a flipped bit elsewhere. It is different every time, so the report will differ: some changes damaged, some missing, sometimes a page that cannot be read as a table.

The cave is the Pitfall sample with four station notes added, in this order: "Tight squeeze here", "Good air, dry floor", "Water rising in spring", "Bolt needs replacing". A copy kept before the last note was written is whole, so Repair finds most of the damage there. Often it finds all of it; sometimes a change is left that could not be saved. Repair it as above. Open the sample again for a fresh one.

## Related

[Caves: opening, starting and surface data](caves)
