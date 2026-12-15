# AI profiles (`ai/*.txt`)

TA's computer players carried a second layer of tuning beside their build lists: a text file per
style of play, `ai/<name>.txt`, saying how strongly the computer builds each unit and how many of
one it may keep standing. A map names one in its schema (`aiprofile`), and the battle reads it
through the mounted game. TA Reborn plays this layer as TA did, down to its quirks, on top of its
own computer players.

The install must be present: profiles are read from the game's folders and archives at runtime
(`ai/default.txt` and its kin come from `rev31.gp3`, `krogoth.txt` from `ccdata.ccx`), nothing of
them is carried in the repository.

## What a profile says

A profile is a list of lines, grouped under `plan` blocks:

```
plan medium
Weight CORFINK 0.5
Limit PLANT 3
plan hard
Weight CORFINK 1.5
```

* `plan any` opens the block for every difficulty; `plan easy`, `plan medium` and `plan hard` for
  that one. TA reads only the first argument: a `plan` line with no argument or an unknown one
  closes the block, and every `plan` line resets it, so lines before any `plan` line, and lines
  under a closed block, apply nowhere. (TA's engine behaved so, and this reader behaves so with
  it; TA's own profiles use the three difficulty words only.)
* `Weight <name> <value>` multiplies the matched units' build weight. Weights start at 100 and
  stay within 0 and 100; a weight of 0 keeps the computer from building the unit at all.
* `Limit <name> <value>` sets the matched units' limit: how many of one the computer keeps
  standing. `0` bans the unit, `-1` leaves it unlimited. A missing or malformed value reads as 0,
  and a valueless `Limit` genuinely bans the unit, exactly as `ai/missions.txt`'s does in TA.
* `//` starts a comment to the end of the line. Keywords, difficulties, unit names and category
  words are all matched case-insensitively.

A name resolves against the units of the battle, two ways. An exact unit name hits that one unit.
A miss falls back to every unit whose TDF `Category=` lists the name as a word (`ARM`, `CORE`,
`PLANT`, `CONSTR`, `LEVEL3`, ...), which is how one line reaches a whole family. An exact hit
locks the unit against later lines, so a broad category line cannot undo a specific one written
before it; weights and limits keep their locks apart. Values are read the way TA's C runtime read
them, and weights are applied in file order, each one clamped as it goes, which makes the order
matter: TA's own profiles rely on it.

## How a battle plays them

A battle reads the map's `aiprofile` once, at its start, lowercased, as `ai/<name>.txt`. A file
that is not there (or not readable) leaves the computers at their defaults, and the game says so
in its log. A name in the profile that no unit is, and no unit's category carries, is passed by
the same way, with a word of it in the log: TA's profiles carry a few such names from units that
never shipped, and TA's resolver no-ops past them without a word.

From then on the profile shapes every choice the computers make:

* **Weights** scale how the computers value a unit. A build option's score is weighed by it, the
  price they weigh a unit at is scaled by it (a low weight makes a unit dearer to build), and the
  work a builder puts into a job is scaled by it. A weight of 0 removes the option outright.
* **Limits** cap how many of a type a computer keeps standing: at their limit, it builds no more
  of that type until losses bring it back under.

They sit on top of what the computers already do, never instead of it. What the computers build
from stays the mod's: the units' data and the side data's `[CANBUILD]` lists, as ever. A profile's
limits **intersect** the computers' own caps; they never replace them, and a limit the computers
would not reach anyway changes nothing.

## Why it scales to any roster

The layer resolves by name and category, never by a fixed list of units, so it carries to any
battle's units:

* A unit a profile does not name keeps its default weight (100) and no limit: a mod's units play
  at full weight unless the map's profile says otherwise, and a mod's own `ai/` files can weigh
  and limit them by name or category like anyone's.
* A category line (`Weight CONSTR 0.5`, `Limit plant 3`) reaches every unit carrying the word,
  including units a mod adds with the same categories, and new units named in a TDF `Category=`
  join the family at once.
* The ten profiles the install ships name units of TA's roster; against a mod's roster they weigh
  and limit what they can and pass the rest by, which is what TA's own engine did with them.

## Difficulties

The profiles' three difficulties map onto the game's three: Easy plays `plan easy`, **Normal
plays `plan medium`**, Hard plays `plan hard`. (TA's own medium plans are the game's normal play;
the naming is TA's, not a difference in strength.)

## What they do not touch

* **Transports.** The install's profiles weigh no transport, and none is weighed here: choosing
  a ride stays as it was.
* **Priority builds.** A mission's `BuildPriority` units are built ahead of everything else, as
  TA's editor meant them to be; a profile's weights do not argue with them.
* **The TDF's own `ai_weight` and `ai_limit`.** TA's engine parsed these fragments and never read
  them, a defect of its last years; TA Reborn reads nothing from them either.

## For mod makers

A mod's `ai/` files are played: a map of the mod's (or any map's) names one, and the battle reads
it from the mod first, as it reads everything else the mod carries. The mod check notes the files
(`engine.ai_profiles`) and checks that a map's `aiprofile` names a file that is there, in the mod
or in the game ([MOD_VALIDATION.md](MOD_VALIDATION.md)).

To read a profile's effect without playing it, `ta-tools ai-profile <name>` resolves it against
the game's units and prints the weight and limit each ends up with, with the names the profile
holds that no unit answers to. `--difficulty` picks the plan (Easy, Normal, Hard), `--unit <name>`
narrows to one unit, `--json` prints the report; with no name it lists the profiles the game
carries.

The format's reader is `crates/ta_data/src/ai_profile.rs`, tested against the install's own
profiles; where the computers weigh and limit, in `crates/ta_ai`, is told in
[ARCHITECTURE.md](ARCHITECTURE.md).