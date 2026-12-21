# Generated from FR-KESSEL-072 (revision 9). Do not hand-edit.
# Fixtures: tests/fixtures/27318942/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-19;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423.
# tests/fixtures/27318942-missions/ and tests/fixtures/27318942-two-missions/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-21; their version.txt as tests/fixtures/27318942/'s.
Feature: Missions and eras are decoded as the quest research proved them, and published as the missions, eras and era_mission views

  @criterion-01a28d84-d081-73a4-9b6d-e20b5f4be0bf
  # crate: the kessel app
  Scenario: A Jedi Knight's mission page for Enemy Force
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.location.tython.class.jedi_knight.enemy_force and qst.location.tython.class.jedi_knight.reward_weapon_of_the_jedi_light
    When kessel loads the fixture and publishes the live line's views file
    Then missions holds one row keyed qst.location.tython.class.jedi_knight.enemy_force, named "Enemy Force"
    And its kind is class, its faction republic and its planet tython
    And its icon is cdx.location.tython.flesh_raider_territory
    And its minimum level is 1, its difficulty qstDifficultyNormal and its Command XP 600
    And the row keyed qst.location.tython.class.jedi_knight.reward_weapon_of_the_jedi_light, named "Weapon of the Light Jedi", gives Command XP 600 and no minimum level or difficulty, because its bytes carry neither

  @criterion-01a28d84-d081-73a4-9b6d-e20c332deb77
  # crate: the kessel app
  Scenario: Enemy Force's objectives read in order
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.location.tython.class.jedi_knight.enemy_force and qst.location.tython.class.jedi_knight.attack_of_the_flesh_raiders
    When kessel loads the fixture and publishes the live line's views file
    Then enemy_force's row gives one branch, 0, with eight steps, 0 to 7, holding eleven tasks
    And step 0 task 0 has hook ON START, 8572565631771144812
    And step 1 task 0 is "Explore the Ancient Shrine", hook ON HYDRA, 2307017694886490012, named hook_locate_the_ancient_shrine, map note mpn.location.tython.class.jedi_knight.enemy_force.ancient_shrine
    And step 3 holds task 0 "Defeat Flesh Raider Ravagers" and task 1 "Defeat the Flesh Raider Ravager Chieftain", each hook ON DEATH, -1148214344282693742, each map note a:enc.location.tython.class.jedi_knight.enemy_force.flesh_raider_leader
    And step 5 holds tasks 0, 1 and 2, "Plant a Device in Sector 01", "Plant a Device in Sector 02" and "Plant a Device in Sector 03", each hook ON USE, 4359341453620240275, with map notes mpn.location.tython.class.jedi_knight.enemy_force.sector_01, sector_02 and sector_03
    And step 7 task 0 is "Return to Master Orgus", hook ON END, -3973526218951927179, map note spn.location.tython.class.jedi_knight.multi_new.master_orgus_din_matriarchs_building;npc.location.tython.class.jedi_knight.multi_new.master_orgus_din;439168995950592
    And each of enemy_force's eleven tasks counts 1, while attack_of_the_flesh_raiders branch 0 step 3 task 0, "Defeat Flesh Raiders", hook ON DEATH, counts 10

  @criterion-01a28d84-d081-73a4-9b6d-e20d47e3fb25
  # crate: the kessel app
  Scenario: Hero Worship says which missions unlock it
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.location.tython.class.jedi_knight.enemy_force, qst.location.tython.world.hero_worship_no_reward and every mission their requirements name
    When kessel loads the fixture and publishes the live line's views file
    Then enemy_force's requirements are qst.location.tython.class.jedi_knight.high_tech_savages complete
    And the requirements of hero_worship_no_reward, named "Hero Worship", are, in postfix order: qst.location.tython.class.jedi_knight.high_tech_savages complete, qst.location.tython.class.jedi_wizard.pilgrims complete, OR, qst.location.tython.world.hero_worship_credits active, NOT, AND, qst.location.tython.world.hero_worship_credits complete, NOT, AND, qst.location.tython.world.hero_worship_gadget active, NOT, AND, qst.location.tython.world.hero_worship_gadget complete, NOT, AND

  @criterion-01a28d84-d081-73a4-9b6d-e20eb4d3a40b
  # crate: the kessel app
  Scenario: A Tython mission requires another mission's variable
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.location.tython.world.combat_leadership_mark_iv and qst.alliance.utility.optional_mission_hidden
    When kessel loads the fixture and publishes the live line's views file
    Then the requirements of qst.location.tython.world.combat_leadership_mark_iv include the variable at slot 258 of qst.alliance.utility.optional_mission_hidden

  @criterion-01a28d84-d081-73a4-9b6d-e20fd5f9885f
  # crate: the kessel app
  Scenario: Pushback requires access to its daily area
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.exp.02.yavin_4.world.pushback and cnd.exp.02.yavin.daily_access
    When kessel loads the fixture and publishes the live line's views file
    Then the row keyed qst.exp.02.yavin_4.world.pushback, named "[DAILY] Pushback", requires the condition cnd.exp.02.yavin.daily_access
    And its requirement expression holds no token

  @criterion-01a28d2f-7f50-77da-b315-a1915fc3b239
  # crate: the kessel app
  Scenario: Debriefing names a prerequisite the build does not ship
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.location.hoth.class.sith_warrior.debriefing and qst.location.open_world.imperial.act_2.sith_warrior.ambush; build 27318942 holds no object with GUID E00066C42602ED8C
    When kessel loads the fixture and publishes the live line's views file
    Then the requirements of qst.location.hoth.class.sith_warrior.debriefing, named "Debriefing", are, in postfix order: qst.location.open_world.imperial.act_2.sith_warrior.ambush complete; mission E00066C42602ED8C eligible, marked not in the build; OR

  @criterion-01a28d84-d081-73a4-9b6d-e2109010984e
  # crate: the kessel app
  Scenario: A Fallen Empire chapter's rewards, set by set
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.exp.seasons.01.ep_02, qst.location.tython.class.jedi_knight.5_dark_temptations, qst.location.tython.class.jedi_knight.enemy_force, qstRewardsInfoPrototype and the items their reward sets name
    When kessel loads the fixture and publishes the live line's views file
    Then the row of qst.exp.seasons.01.ep_02, "Chapter II: A Dream of Empire", gives under branch 0 three sets, in order: -6212713595197186655, -7991442553354166147 and -2813293205257253871
    And the first set holds 17 rows, 2 always granted and 15 chosen, among them itm.gen.quest.caster_dps_will.ilvl_0092.premium.offhand_force_focus, "Outlander Force-Lord's Focus MK-6", chosen, quantity 1, levels 1 to 85, for class.pc.sith_sorcerer and class.pc.jedi_wizard
    And the second holds itm.loot.token.motf.currency1, "Force Imbued Fragment", always granted, levels 1 to 85, under the condition cnd.metrics.is_level_85_plus: quantity 5 at difficulty 1, 10 at difficulty 2 and 25 at difficulty 3
    And the third holds itm.loot.token.war_commendation, "Tech Fragments", always granted, under the condition cnd.metrics.is_level_75_plus: quantity 30 at difficulty 1, 60 at 2 and 100 at 3
    And the row of qst.location.tython.class.jedi_knight.5_dark_temptations gives under branch 0 one set, 3895237419641855399, of 58 rows, 3 of them chosen: itm.companion.skin.t7.skin.custom_01, custom_02 and custom_03, "T7 Customization 1" to "T7 Customization 3", each quantity 1, levels 1 to 85, every class
    And the row of qst.location.tython.class.jedi_knight.enemy_force gives under branch 0 one set, 326712300848811124, of 415 rows, all always granted, among them itm.loot.lockbox.credits_medium_018, "Simple Medium Credit Box", quantity 1, levels 1 to 85
    And no row of the three missions combines its sets

  @criterion-01a28d84-d081-73a4-9b6d-e211d083f855
  # crate: the kessel app
  Scenario: Enemy Force is on Tython and a Fallen Empire chapter is on no planet
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.location.tython.class.jedi_knight.enemy_force and qst.exp.seasons.01.ep_02
    When kessel loads the fixture and publishes the live line's views file
    Then enemy_force's planet is tython
    And the row keyed qst.exp.seasons.01.ep_02, named "Chapter II: A Dream of Empire", gives no planet

  @criterion-01a28d84-d081-73a4-9b6d-e2124174bf60
  # crate: the kessel app
  Scenario: Enemy Force names who grants it, who ends it, its bonus and its place in the story
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding qst.location.tython.class.jedi_knight.enemy_force, the conversations cnv.location.tython.class.jedi_knight_new.ranna_taoven, master_orgus_din, master_bela_kiwiiks and flesh_raider_leader, qst.location.tython.bonus.solo.guardsoftheleader and qstErasPrototype
    When kessel loads the fixture and publishes the live line's views file
    Then enemy_force is granted by cnv.location.tython.class.jedi_knight_new.ranna_taoven and ended by cnv.location.tython.class.jedi_knight_new.master_orgus_din
    And it is progressed by cnv.location.tython.class.jedi_knight_new.master_orgus_din, cnv.location.tython.class.jedi_knight_new.master_bela_kiwiiks and cnv.location.tython.class.jedi_knight_new.flesh_raider_leader
    And its state is changed by all four conversations
    And its bonus mission is qst.location.tython.bonus.solo.guardsoftheleader, "Guards of the Leader"
    And it holds position 3 of the era qstErasPrototype#400000459584dda3#16458619158024900853, "The Jedi Knight's Journey", at rank 1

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
