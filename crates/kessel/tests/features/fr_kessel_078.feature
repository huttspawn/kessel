# Generated from FR-KESSEL-078 (revision 7). Do not hand-edit.
# Fixtures: none; each scenario's builds are made by the test.
Feature: Ryll holds every object once, by its name, with its class and its tree, by change

  @criterion-01a2a4cd-2c7b-777c-bfd7-cf4619197f6e
  # crate: the kessel app
  Scenario: An object's life across builds
    Given two builds of one line made for the test, the second lacking an object of the first, holding one the first lacks, holding one with a changed value, and holding one as it was
    When kessel loads the first, then the second, then the second again
    Then the new object begins at the second build
    And the missing one ends there
    And the changed one has a row for each build, naming its tree in each
    And the one that did not change has the first build's row alone
    And the third load writes nothing

  @criterion-01a2a4cd-2c7b-777c-bfd7-cf47e0ceae9d
  # crate: the kessel app
  Scenario: A PTS build stands beside live
    Given kessel has loaded a live build, and a PTS build of a later day that holds one object the live one does not
    When kessel loads the PTS build
    Then no ryll_ table holds a row at the PTS build's valid time
    And the pts_ table of objects holds one row, the object live does not hold
