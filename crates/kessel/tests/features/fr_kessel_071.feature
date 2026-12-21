# Generated from FR-KESSEL-071 (revision 8). Do not hand-edit.
# Fixtures: tests/fixtures/27318942/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-19;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423;
# tests/fixtures/26759779/, cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) on 2026-12-19;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
# tests/fixtures/27318942-missions/ and tests/fixtures/27318942-two-missions/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-21; their version.txt as tests/fixtures/27318942/'s.
Feature: Each line's latest build is published as one views file, arranged from decoded facts

  @criterion-01a28d84-d07e-7550-8301-8222141ab5a8
  # crate: the kessel app
  Scenario: A load publishes the eras views
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and the conditions, codex entries and missions it names
    When kessel loads the fixture and publishes the live line's views file
    Then the live line's views file holds the tables eras and era_mission
    And eras has a column for each fact FR-KESSEL-072 gives an era spec, and era_mission one for each fact it gives a mission at an era position

  @criterion-01a28d2f-7f50-77da-b315-a186b1b65e89
  # crate: the kessel app
  Scenario: Each mission's row is keyed by its FQN
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.location.tython.class.jedi_knight.enemy_force and qst.location.tython.class.jedi_knight.attack_of_the_flesh_raiders
    When kessel loads the fixture and publishes the live line's views file
    Then missions holds exactly two rows, keyed qst.location.tython.class.jedi_knight.enemy_force and qst.location.tython.class.jedi_knight.attack_of_the_flesh_raiders

  @criterion-01a28d84-d07e-7550-8301-82231e7d5132
  # crate: the kessel app
  Scenario: Each era spec's row is keyed by its row name
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype
    When kessel loads the fixture and publishes the live line's views file
    Then eras holds 23 rows, each keyed qstErasPrototype#400000459584dda3# followed by its spec's key
    And The Jedi Knight's Journey is keyed qstErasPrototype#400000459584dda3#16458619158024900853 and Masters of the Force qstErasPrototype#400000459584dda3#5623601407617973167

  @criterion-01a28d84-d07e-7550-8301-8224812363b2
  # crate: the kessel app
  Scenario: A position's era_mission rows are keyed by the era, the position and the mission
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and the missions The Jedi Knight's Journey names
    When kessel loads the fixture and publishes the live line's views file
    Then era_mission holds a row keyed (qstErasPrototype#400000459584dda3#16458619158024900853, 17, qst.location.taris.class.jedi_knight.a_more_immediate_concern) and one keyed (qstErasPrototype#400000459584dda3#16458619158024900853, 17, qst.location.taris.class.jedi_knight.an_opportunity_too_good_to_pass_up)
    And no other row has either key

  @criterion-01a28d2f-7f50-77da-b315-a188ae3d3bb6
  # crate: the kessel app
  Scenario: Each era row says when it last changed
    Given kessel has written the live line's views file from a fixture cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) holding qstErasPrototype and the conditions, codex entries and missions it names
    When kessel loads a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding the same objects, and publishes the live line's views file
    Then the eras row qstErasPrototype#400000459584dda3#5623601407617973167 and the rows qstErasPrototype#400000459584dda3#2733143729915639028 and qstErasPrototype#400000459584dda3#14201334780203198517 carry the 8.0 build as the one they last changed in
    And the row qstErasPrototype#400000459584dda3#16458619158024900853 carries the 7.9 build

  @criterion-01a28d2f-7f50-77da-b315-a1897120aed4
  # crate: the kessel app
  Scenario: Era names read as text
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and its strings
    When kessel loads the fixture and publishes the live line's views file
    Then the eras row qstErasPrototype#400000459584dda3#16458619158024900853 gives the name "The Jedi Knight's Journey", the en-us text of str.gui.quest#836109873447202
    And the row qstErasPrototype#400000459584dda3#5623601407617973167 gives the name "Masters of the Force"

  @criterion-01a28d2f-7f50-77da-b315-a18a085e2e44
  # crate: the kessel app
  Scenario: Loading the same build again changes no row
    Given kessel has written the live line's views file from a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and what it names
    When kessel loads the same fixture again and publishes the views file
    Then every row of eras and era_mission is as it was, byte for byte, and none was rewritten

  @criterion-01a28d84-d07e-7550-8301-82257404b1d2
  # crate: the kessel app
  Scenario: Live 8.0 updates the 7.9 eras
    Given kessel has written the live line's views file from a fixture cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) holding qstErasPrototype and the conditions, codex entries and missions it names
    When kessel loads a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding the same objects, and publishes the live line's views file
    Then eras gains the row qstErasPrototype#400000459584dda3#5623601407617973167, "Masters of the Force", order 10, requirement condition cnd.quests.eras.restrictions.motf, and era_mission gains its 6 rows
    And the rows qstErasPrototype#400000459584dda3#2733143729915639028 and qstErasPrototype#400000459584dda3#14201334780203198517 are rewritten, each giving the completed recap cdx.blurb.storytracker.legacy_of_the_sith.era_lots_completed
    And the era_mission rows at position 19 of qstErasPrototype#400000459584dda3#11661607608961078415 and of qstErasPrototype#400000459584dda3#16151398470398409866, and at position 68 of qstErasPrototype#400000459584dda3#2191632653863256112, are rewritten, each position's two missions with their ranks exchanged
    And every other row of eras and era_mission is left as it was, byte for byte

  @criterion-01a28d2f-7f50-77da-b315-a18cae1dd301
  # crate: the kessel app
  Scenario: The updated eras equal a full 8.0 build
    Given kessel has written the live line's views file from a fixture cut from the live 7.9 build 26759779 (~/swtor/builds/26759779/Assets) holding qstErasPrototype and the conditions, codex entries and missions it names
    When kessel loads a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding the same objects, and publishes the live line's views file
    And kessel writes the 8.0 build's views in full, from the same store, into a second views file
    Then the two files' eras and era_mission tables hold the same rows, byte for byte
