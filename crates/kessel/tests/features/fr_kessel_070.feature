# Generated from FR-KESSEL-070 (revision 8). Do not hand-edit.
# Fixtures: tests/fixtures/27318942/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-19;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423;
# tests/fixtures/26759779/, cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) on 2026-12-19;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Kessel's decoding is one crate anyone can take alone, and each domain is decoded through it in the load's flows, as the team's proven decoder for it decodes it

  @criterion-01a28d2f-7f4f-71a4-96bc-e19d6e96ef17
  # crate: the kessel app
  Scenario: Ryll compares two builds' eras as decoded facts
    Given kessel has loaded a fixture cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) holding qstErasPrototype
    When kessel loads a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype
    Then ryll records, for the 8.0 build, the era spec qstErasPrototype#400000459584dda3#5623601407617973167 as added, with its name "Masters of the Force" and its order 10
    And it records the completed codex recap of qstErasPrototype#400000459584dda3#2733143729915639028 as changed from cdx.blurb.storytracker.legacy_of_the_sith.imperial.era_legacy_of_the_sith_imperial_completed to cdx.blurb.storytracker.legacy_of_the_sith.era_lots_completed

  @criterion-01a28d84-d07e-7550-8301-821ea91fb4d7
  # crate: the kessel app
  Scenario: The Jedi Knight's era is recorded as decoded facts
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and the conditions, codex entries and missions it names
    When kessel loads the fixture
    Then the decoded facts kessel recorded for the 8.0 build hold, under qstErasPrototype#400000459584dda3#16458619158024900853, the era's name "The Jedi Knight's Journey", its order 1, its visibility condition cnd.global.is_knight and its codex recaps cdx.blurb.storytracker.origin.jk.era_origin_jk_overview, era_origin_jk_inprogress and era_origin_jk_completed, each under the name of what it decodes

  @criterion-01a28d2f-7f4f-71a4-96bc-e1a16f9b2975
  # crate: the kessel app
  Scenario: An era whose singleton's bytes changed and whose facts did not records no change
    Given kessel has loaded a fixture cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) holding qstErasPrototype and the conditions, codex entries and missions it names
    When kessel loads a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding the same objects
    Then ryll records no change for qstErasPrototype#400000459584dda3#16458619158024900853, though the singleton holding it differs between the builds, 6,864 bytes in 7.9 and 6,974 in 8.0

  @criterion-01a28d2f-7f4f-71a4-96bc-e1a2f10056ef
  # crate: the kessel app
  Scenario: The era fields no view gives are counted
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype
    When kessel loads the fixture
    Then the load's record of the build counts, under era specs, the fields the eras processor does not decode: 4000004596f3d6f0, 40000045a3fe9d85 and 400003d349287981 on 23 specs, 400003d349287982 on 22 and 400000459584dda8 on 9
