# Generated from FR-KESSEL-077 (revision 3). Do not hand-edit.
# Fixtures: tests/fixtures/27318942-gsf/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-21;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423.
Feature: GSF ships, components and crew are decoded as the GSF research proved them, and published with their stats, costs, upgrades and default loadouts

  @criterion-01a28d84-d084-71b7-a0a2-d80e0807dc1e
  # crate: the kessel app
  Scenario: The F-T6 Rycer's page
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds scFFShipsDataPrototype, scFFShipCostPrototype, pkg.spvp.striker, the 30 components MasterComponentMap lists for the F-T6 Rycer, and the IL-5 Ocula
    When kessel loads the fixture and publishes the live line's views file
    Then gsf_ships holds one row keyed scFFShipsDataPrototype#4000004cd38cb78a#7092766420252289408, named "F-T6 Rycer", whose description begins "The ultimate Imperial dogfighter, the F-T6 Rycer (named for an ace Imperial pilot of the last war)"
    And its permission bit is 1683 and its stats save index 7
    And its faction is imp, as its components' FQNs (..._scs.imp_striker.fighter_a) name it
    And its class is striker, from pkg.spvp.striker, whose 44 chassis stats include STAT_cbt_health_max 1525, stat_spc_power_shields_max 4250, STAT_spc_power_shieldsregenrate 198, stat_spc_power_shields_recentlyconsumed_delay 6, stat_spc_power_blasters_max 110 and stat_spc_power_engines_max 125
    And its price is 1,500 fleet requisition, and it is not a Cartel Market purchase
    And the IL-5 Ocula's row says it is a Cartel Market purchase

  @criterion-01a28d84-d084-71b7-a0a2-d80f877771ad
  # crate: the kessel app
  Scenario: The F-T6 Rycer's loadout
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds scFFShipDefaultLoadoutsPrototype, MasterComponentMap and the F-T6 Rycer's components
    When kessel loads the fixture and publishes the live line's views file
    Then the F-T6 Rycer's default loadout is: in conSlotEquipSCFFPrimaryWeapon Rapid-fire Laser Cannon at position 1 and Heavy Laser Cannon at 2; in conSlotEquipSCFFSecondaryWeapon Concussion Missiles at 3; in conSlotEquipSCFFShieldProjector Quick-Charge Shield at 4; in conSlotEquipSCFFEngine Koiogran Turn at 5
    And in conSlotEquipSCFFCapacitor Range Capacitor at 1001; in conSlotEquipSCFFMagazine Regeneration Extender at 1002; in conSlotEquipSCFFReactor Turbo Reactor at 1003; in conSlotEquipSCFFThruster Power Thrusters at 1004
    And it can take in conSlotEquipSCFFPrimaryWeapon Rapid-fire Laser Cannon, Ion Cannon, Quad Laser Cannon and Heavy Laser Cannon; in conSlotEquipSCFFSecondaryWeapon Proton Torpedoes, Cluster Missiles and Concussion Missiles; in conSlotEquipSCFFEngine Retro Thrusters, Koiogran Turn, Weapon Power Converter and Barrel Roll; in conSlotEquipSCFFAuxSystem Primary Weapon Swap
    And in conSlotEquipSCFFShieldProjector Charged Plating, Quick-Charge Shield, Directional Shield and Feedback Shield; in conSlotEquipSCFFReactor Turbo Reactor, Large Reactor and Regeneration Reactor; in conSlotEquipSCFFThruster Power Thrusters, Turning Thrusters, Speed Thrusters and Regeneration Thrusters
    And in conSlotEquipSCFFCapacitor Damage Capacitor, Frequency Capacitor and Range Capacitor; in conSlotEquipSCFFMagazine Power Pool Extender, Munitions Capacity Extender, Efficient Targeting and Regeneration Extender

  @criterion-01a28d84-d084-71b7-a0a2-d8103fc3686c
  # crate: the kessel app
  Scenario: The Rycer's Rapid-fire Laser Cannon
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a and scFFComponentsCostPrototype
    When kessel loads the fixture and publishes the live line's views file
    Then gsf_components holds one row keyed pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a, for the F-T6 Rycer, named "Rapid-fire Laser Cannon", whose description begins "BlasTech's Spitfire rapid-fire laser cannon"
    And its type is scFFComponentPrimaryWeapon and its slot conSlotEquipSCFFPrimaryWeapon
    And its highest tier is 5 and it unlocks for 1,000 ship requisition
    And its base damage, firing arc and accuracy are each given as not in the client, citing P2 claim 64

  @criterion-01a28d84-d084-71b7-a0a2-d8112addfaf8
  # crate: the kessel app
  Scenario: The Rapid-fire Laser Cannon's upgrades, both choices
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding pweap_imp_striker_rapid_fire_scs.imp_striker.fighter_a, scFFComponentUpgradePackagesPrototype, its tal.spvp.laser.rapid_fire_laser.* talents and scFFComponentUpgradesCostPrototype, and their strings
    When kessel loads the fixture and publishes the live line's views file
    Then its tier 1 is tal.spvp.laser.rapid_fire_laser.tier_1, "Increased Damage", with stat_spc_damage 0.05, for 500 ship requisition
    And tier 2 is tier_2, "Reduced Power Cost", with stat_spc_weapon_power_draw -0.1, for 1,250; and tier 3 is tier_3, "Ignore Armor", with stat_spc_armor_penetration 1.0, for 2,500
    And tier 4, for 5,000, offers choice 1, tier_4a, "Increased Critical Hit Chance", with STAT_spc_crit_chance 0.08, and choice 2, tier_4b, "Improved Firing Arc and Tracking", with stat_spc_firing_arc 1.0 and stat_spc_weapon_tracking_bonus 0.05
    And tier 5, for 7,500, offers choice 1, tier_5a, "Increased Hull Damage", with stat_spc_hull_efficiency 0.16, and choice 2, tier_5b, "Increased Shield Damage", with stat_spc_shield_efficiency 0.18

  @criterion-01a28d84-d084-71b7-a0a2-d8122a78fae7
  # crate: the kessel app
  Scenario: The Rycer's Koiogran Turn
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding eng_imp_striker_koiogran_scs.imp_striker.fighter_a, abl.spvp.engine.koiogran, scFFComponentUpgradePackagesPrototype, its tal.spvp.engine.koiogran_turn.* talents and both cost prototypes, and their strings
    When kessel loads the fixture and publishes the live line's views file
    Then gsf_components holds one row keyed eng_imp_striker_koiogran_scs.imp_striker.fighter_a, named "Koiogran Turn", of type scFFComponentEngine in slot conSlotEquipSCFFEngine, highest tier 3, unlocking for 750 ship requisition
    And its tier 0 is the ability abl.spvp.engine.koiogran, "Koiogran Turn", with cooldown_seconds 20
    And its tiers 1 and 2 are tal.spvp.engine.koiogran_turn.tier1 and tier2, for 500 and 1,250 ship requisition, and tier 3, for 5,000, offers tier3a, with stat_spc_engine_speed_multiplier 0.1, and tier3b, with stat_spc_turn_rate_modifier 0.1

  @criterion-01a28d84-d084-71b7-a0a2-d8132c969f7b
  # crate: the kessel app
  Scenario: Koiogran Turn's unlabelled stat
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) holding eng_imp_striker_koiogran_scs.imp_striker.fighter_a and abl.spvp.engine.koiogran
    When kessel loads the fixture and publishes the live line's views file
    Then the ability of eng_imp_striker_koiogran_scs.imp_striker.fighter_a gives its stat 0x0403, 1.0, by its id, marked unlabelled

  @criterion-01a28d84-d084-71b7-a0a2-d814061a9e14
  # crate: the kessel app
  Scenario: The infiltrator ships are not published
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds the 40 ships of scFFShipDataShips, among them the six whose stat package is pkg.spvp.infiltrator (ICA-X Tormentor, ICA-2B Frostburn, ICA-3A - Sable Claw, X7-Mirage, X5-Whisper and Banshee), and all 1,128 component copies, 168 of them on those six ships, and scffCrewPrototype and scffCrewPackagesPrototype
    When kessel loads the fixture and publishes the live line's views file
    Then gsf_ships holds 34 rows and none for the six infiltrator ships
    And gsf_components holds 960 rows and none for a component of ship code disabler_a, ambusher_b or combat_c, such as pweap_rep_infiltrator_burst_laser_scs.rep_infiltrator.disabler_a
    And no gsf_crew row names the crew package -1948357924299688865, which only those six ships name, although that package lists npc.companion.spvp.republic.ashy among the Republic's defaults

  @criterion-01a28d84-d084-71b7-a0a2-d81567c2f9ab
  # crate: the kessel app
  Scenario: Two crew members' pages
    Given a fixture cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) that holds scffCrewPrototype, scffCrewPackagesPrototype and scFFShipsDataPrototype
    When kessel loads the fixture and publishes the live line's views file
    Then gsf_crew holds one row keyed scffCrewPrototype#4000004193325efa#2794945964843051730 whose companion is npc.companion.spvp.republic.ashy and whose faction is rep, the faction of the 20 ships whose scFFShipFaction, 1086966210362573345, keys the by-faction list that holds it
    And its positions are scffCrewPosition_Engineering and scffCrewPosition_CoPilot, its passives tal.spvp.crew.engineering.weapon_power_pool and tal.spvp.crew.engineering.engine_power_efficiency, its active ability abl.spvp.crew.active.slicers_loop, and its experience cost 600
    And it is the Republic's default Engineering crew member in the crew packages of the scouts, strike fighters, gunships and bombers, and their default CoPilot in the scouts' and strike fighters' packages
    And the row keyed scffCrewPrototype#4000004193325efa#1008447627379505762 gives companion npc.companion.smuggler.risha, positions scffCrewPosition_Engineering and scffCrewPosition_CoPilot, passives tal.spvp.crew.engineering.engine_power_pool and tal.spvp.crew.engineering.weapon_power_pool, active ability abl.spvp.crew.active.servo_jammer, experience cost 600, and no crew package in which it is a default
