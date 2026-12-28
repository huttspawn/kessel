# Generated from FR-KESSEL-080 (revision 7). Do not hand-edit.
# Fixtures: none; each scenario's builds are made by the test.
Feature: Every placed game thing is linked to its room, its area and its planet, and has its world position

  @criterion-01a2b9de-b297-7069-9eb6-27515ef116ef
  # crate: the kessel app
  Scenario: Where an NPC stands
    Given a build made for the test: a spawner names an NPC and an encounter names the spawner; an area's one room places the encounter at (10, 0, 5) with a yaw of 90 degrees, and a slot of the encounter whose parent is that instance and whose local position is (1, 0, 0); and the galaxy map names a codex entry for the area
    When kessel loads the build
    Then a walk back from the NPC reaches the spawner, the encounter, both placements, the room and the area
    And the area links to the codex entry
    And the slot's placement stands at (10, 0, 4) with a yaw of 90 degrees

  @criterion-01a2b9de-b297-7069-9eb6-27520dab29c8
  # crate: the kessel app
  Scenario: A room places a thing elsewhere, and stops placing another
    Given two builds of one line made for the test, whose one room places two spawners in the first; in the second it places the first of them at another position and lacks the other
    When kessel loads the first, then the second, then the second again
    Then the moved placement has a position for each build, and the first build's thing and link rows alone
    And the other placement, its links and its position end at the second build
    And the third load writes nothing

  @criterion-01a2ba25-0d89-76ab-bb9f-2cc7580fddde
  # crate: the kessel app
  Scenario: A flashpoint stands on its planet
    Given a build made for the test that holds two areas' files: the galaxy map names a codex entry for the first only, a phase names the second as the area it loads and the first as the area it exits to, and a trigger in a room of the first names the phase, in property d84fb395, without its phs., with the volume type 4
    When kessel loads the build
    Then the phase links to each area by the field that names it
    And the trigger is a placement of that room, linked to the phase by the property, and its position's row has the volume type 4
    And a walk from the second area through the phase and the first area reaches the codex entry
