# Generated from FR-KESSEL-037 (revision 10). Do not hand-edit.
# Fixtures: tests/fixtures/live/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Labels the client proves are stored with their proof, and unproved names as what they are

  @criterion-01a2a4a9-5ebe-731f-9b6f-bbb73bdeefc9
  # crate: the kessel app
  Scenario: What a build holds reads by name
    Given a build made for the test, whose client.gom holds a class and a field whose hashes prove names kessel carries, and which holds a string table its manifest lists
    When kessel loads it
    Then the class and the field read by those names, each proved by its hash
    And the string table reads by its path
