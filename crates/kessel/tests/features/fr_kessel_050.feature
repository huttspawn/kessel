# Generated from FR-KESSEL-050 (revision 16). Do not hand-edit.
# Fixtures: tests/fixtures/ and kessel-proc's tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Area, room, XML, script and icon files are read and decoded by the load's read step

  @criterion-01a242e5-42fc-7ac1-ad1b-7b2d911c9730
  # crate: the kessel app
  Scenario: An area and its room are in the record
    Given an assets directory holding one area file and one room file, from the repository's fixtures
    When kessel's agent loads it
    Then spice holds the area's tree, with its room names and its asset table
    And spice holds the room's tree, with one record for each placed instance

  @criterion-01a29b7c-562a-7496-8a63-9a48599d41cd
  # crate: the kessel app
  Scenario: A build's scripts and data files are in the record
    Given an assets directory holding one data XML file, one compiled script and scriptdef.list, from the repository's fixtures or made by the test
    When kessel's agent loads it
    Then spice holds the XML file's tree, and the script's tree with its body's offset and size
    And spice_script_listed holds a row for each record of scriptdef.list
