# Generated from FR-KESSEL-072 (revision 7). Do not hand-edit.
# Fixtures: tests/fixtures/27318942/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-19;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423.
Feature: Missions and eras are decoded as the quest research proved them, and published as the missions, eras and era_mission views

  @criterion-01a28d84-d081-73a4-9b6d-e213107bbcdb
  # crate: the kessel app
  Scenario: The Story tab's eras
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and the conditions and codex entries it names
    When kessel loads the fixture and publishes the live line's views file
    Then eras holds 23 rows, over orders 1 to 10
    And the row keyed qstErasPrototype#400000459584dda3#16458619158024900853 is "The Jedi Knight's Journey", order 1, visibility condition cnd.global.is_knight, no requirement condition, codex recaps cdx.blurb.storytracker.origin.jk.era_origin_jk_overview, cdx.blurb.storytracker.origin.jk.era_origin_jk_inprogress and cdx.blurb.storytracker.origin.jk.era_origin_jk_completed
    And the row keyed qstErasPrototype#400000459584dda3#16853832845285691848 is "Interlude", order 2, visibility condition cnd.global.is_rep, requirement condition cnd.quests.eras.restrictions.pre_rothc_interlude, codex recaps cdx.blurb.storytracker.interlude.republic.era_interlude_republic_overview, era_interlude_republic_inprogress and era_interlude_republic_completed
    And the row keyed qstErasPrototype#400000459584dda3#10186152478970502608 is "Knights of the Fallen Empire", order 5, no visibility condition, requirement condition cnd.quests.eras.restrictions.kotfe
    And the row keyed qstErasPrototype#400000459584dda3#5623601407617973167 is "Masters of the Force", order 10, no visibility condition, requirement condition cnd.quests.eras.restrictions.motf

  @criterion-01a28d84-d081-73a4-9b6d-e2148256b8c7
  # crate: the kessel app
  Scenario: The Jedi Knight's Journey lists its missions in story order
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype and the 66 missions the Jedi Knight's era spec names
    When kessel loads the fixture and publishes the live line's views file
    Then era_mission holds 66 rows for qstErasPrototype#400000459584dda3#16458619158024900853, over positions 1 to 65
    And positions 1, 2 and 3 hold qst.location.tython.class.jedi_knight.attack_of_the_flesh_raiders, qst.location.tython.class.jedi_knight.high_tech_savages and qst.location.tython.class.jedi_knight.enemy_force, each at rank 1
    And position 17 holds qst.location.taris.class.jedi_knight.a_more_immediate_concern at rank 1 and qst.location.taris.class.jedi_knight.an_opportunity_too_good_to_pass_up at rank 2
    And position 65 holds qst.location.open_world.republic.act_3.jedi_knight.doomsday

  @criterion-01a28d84-d081-73a4-9b6d-e215bf326b23
  # crate: the kessel app
  Scenario: A consumer is not told a character's era state
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qstErasPrototype
    When kessel loads the fixture and publishes the live line's views file
    Then eras has no column for an era's state, and the row qstErasPrototype#400000459584dda3#16458619158024900853 gives no completion state
