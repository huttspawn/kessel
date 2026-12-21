# Generated from FR-KESSEL-078 (revision 2). Do not hand-edit.
# Fixtures: tests/fixtures/27318942_tython/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-21;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423;
# tests/fixtures/27318942/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-19;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423;
# tests/fixtures/26759779/, cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) on 2026-12-19;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Ryll holds every game thing as a node typed by its client class, by change

  @criterion-01a29716-de51-7614-9089-867b6b99598d
  # crate: the kessel app
  Scenario: Tython's things are typed by what the client says they are
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding Tython's missions, its codex entries and qstErasPrototype
    When kessel loads the fixture
    Then every mission of the fixture is a node of type qstQuestDefinition
    And every codex entry is a node of type cdxType
    And every era of qstErasPrototype is a node of type 'row of qstErasPrototype'

  @criterion-01a29716-de51-7614-9089-867c605c6aaf
  # crate: the kessel app
  Scenario: Ryll holds a thing's life across builds, and nothing more
    Given fixtures cut from the live 7.9 build 26759779 and the live 8.0 build 27318942
    When kessel loads 7.9, then 8.0, then 8.0 again
    Then a thing 8.0 adds has one node row, weight 1, at 8.0's valid time
    And a thing 8.0 drops has a row of weight -1 at 8.0's valid time
    And a thing both builds hold has its one row from 7.9 and none from 8.0
    And the second load of 8.0 writes no node row
