# Generated from FR-KESSEL-030 (revision 11). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) and the 8.0 PTS install (~/swtor-pts/Assets) on 2026-12-04;
# live version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121;
# PTS version.txt: apesVersion=2676.25.0, codeChangelist=1079511, dbVersion=20250326000554.
# tests/fixtures/quest/, cut from the live install on 2026-12-20: its version.txt: apesVersion=3127.1.1, codeChangelist=1079924, dbVersion=20261211021423.
Feature: After the baseline, a load sends only what changed

  @criterion-01a24289-b693-72e2-b087-6a58927b419e
  # crate: the kessel app
  Scenario: An unchanged file adds only its entry row
    Given a build spice holds
    And a new build with a file whose key, crc32 and sha256 match a file of that build
    When kessel's agent loads the new build
    Then that file adds its spice_file row and nothing else

  @criterion-01a24289-b693-72e2-b087-6a69c40c4b47
  # crate: the kessel app
  Scenario: A file whose sha256 differs is treated as changed
    Given a build spice holds
    And a new build with a file whose key and crc32 match a file of that build and whose sha256 differs
    When kessel's agent loads the new build
    Then the producer cuts that file into its units

  @criterion-01a24289-b693-72e2-b087-6a77cf08a54a
  # crate: the kessel app
  Scenario: A changed file's placements are written by its read step
    Given a fixture assets directory cut from the live install holding one bucket file
    When kessel's agent loads it
    Then spice holds one spice_unit_in row for every unit the bucket places, written by the bucket's read step

  @criterion-01a24289-b693-72e2-b087-6a84b24a93c0
  # crate: the kessel app
  Scenario: A unit spice holds is not decoded again
    Given kessel has loaded a fixture assets directory cut from the live install holding one bucket file
    When kessel's agent loads the same bucket changed in one object
    Then only the changed object is decoded; the bucket's other objects keep their spice_unit rows as they were

  @criterion-01a24289-b693-72e2-b087-6a98ceb4637a
  # crate: the kessel app
  Scenario: An entry is sent as one read event
    Given a fixture assets directory cut from the live install holding one bucket file
    When kessel's agent loads it
    Then the producer sent exactly one read event for the bucket, naming the build, the archive, the entry's key and crc32, and the kind object

  @criterion-01a24289-b693-72e2-b087-6aa43593825e
  # crate: the kessel app
  Scenario: A read event carries no bytes
    Given a fixture assets directory cut from the live install holding one bucket file
    When kessel's agent loads it
    Then the bucket's read event holds none of the bucket's bytes

  @criterion-01a24289-b693-72e2-b087-6ab5bdc3cf78
  # crate: the kessel app
  Scenario: A unit the byte store lacks has its bytes written
    Given a changed file holding a unit whose bytes the byte store lacks
    When kessel's agent loads the build
    Then the byte store holds that unit's bytes under its content hash

  @criterion-01a24289-b693-72e2-b087-6acbf5dffbdf
  # crate: the kessel app
  Scenario: The baseline load decodes everything
    Given an empty spice and a fixture assets directory cut from the live install
    When kessel's agent loads it
    Then every file of a kind kessel reads is cut, and every unit holds its tree

  @criterion-01a2428e-769f-7a92-ba9a-ad6820514126
  # crate: the kessel app
  Scenario: The check event follows the load's last event
    Given a fixture assets directory cut from the live install
    When kessel's agent loads it
    Then the build's check event is sent once, after two reads of _events at least two heartbeats apart found no event of the load lanes left to do
    And spice_check holds the build's rows

  @criterion-01a2428e-769f-7a92-ba9a-ad7dadca49ab
  # crate: the kessel app
  Scenario: No check event while an event of the load is left to do
    Given a load whose last read event in the load lanes has no 2 and no -1
    When the producer reads _events twice, two heartbeats apart
    Then the producer does not send the build's check event

  @criterion-01a24357-7f4a-7911-a950-e39358ada8f7
  # crate: the kessel app
  Scenario: A string table's read event carries its path
    Given a fixture assets directory cut from the live install holding the en-us string table str.gui.quest
    When kessel's agent loads it
    Then the table's read event carries its path, /resources/en-us/str/gui/quest.stb

  @criterion-01a24357-7f4a-7911-a950-e3b6cc63af0e
  # crate: the kessel app
  Scenario: A file is written whole by its read step
    Given a fixture assets directory cut from the live install holding one bucket file
    When kessel's agent loads it
    Then the bucket's spice_file row, its spice_unit_in rows, its new units and their trees are written in one transaction by its read step

  @criterion-01a24357-7f4a-7911-a950-e3c6b58f7b61
  # crate: the kessel app
  Scenario: Event type numbers are public
    Given the kessel app crate
    When its public items are listed
    Then the event type numbers the producer sends are among them as constants
