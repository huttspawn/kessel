# Generated from FR-KESSEL-079 (revision 3). Do not hand-edit.
# Fixtures: tests/fixtures/27318942_enemy_force/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-21;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423;
# tests/fixtures/27318942_dropped/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-21;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423;
# tests/fixtures/26759779_dropped/, cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) on 2026-12-21;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: An edge between two things is written only where a proven field names it

  @criterion-01a29716-de51-7614-9089-867d3f192cc0
  # crate: the kessel app
  Scenario: A mission's map notes are edges, its unproven references are not
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.location.tython.class.jedi_knight.enemy_force and the map-note templates it names
    When kessel loads the fixture
    Then enemy_force has an edge to each map note its tasks name, named qstTaskMapNoteList
    And enemy_force has no edge in a field the edge list does not hold

  @criterion-01a29716-de51-7614-9089-867e1c5dafcb
  # crate: the kessel app
  Scenario: An edge ends when the client drops it
    Given fixtures cut from the live 7.9 build 26759779 and the live 8.0 build 27318942 holding an object whose reference in a listed field 8.0 drops
    When kessel loads 7.9, then 8.0
    Then that edge has a row of weight -1 at 8.0's valid time
    And a walk from the object as of 8.0 does not reach the dropped target, and a walk as of 7.9 does
