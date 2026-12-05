# Generated from FR-KESSEL-030 (revision 6). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) and the 8.0 PTS install (~/swtor-pts/Assets) on 2026-12-04;
# live version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121;
# PTS version.txt: apesVersion=2676.25.0, codeChangelist=1079511, dbVersion=20250326000554.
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
  Scenario: A changed file's placements are sent
    Given a new build with a changed file
    When kessel's agent loads the new build
    Then the producer sends one event holding that file's spice_unit_in rows as a list, and spice_unit_in holds a row for each unit of that file

  @criterion-01a24289-b693-72e2-b087-6a84b24a93c0
  # crate: the kessel app
  Scenario: A unit spice holds sends no event
    Given a changed file holding a unit spice already holds
    When kessel's agent loads the build
    Then no unit event is sent for that unit

  @criterion-01a24289-b693-72e2-b087-6a98ceb4637a
  # crate: the kessel app
  Scenario: A new unit sends one event with its hash, kind and size
    Given a changed file holding a unit spice does not hold
    When kessel's agent loads the build
    Then one event is sent for that unit, carrying its content hash, its kind and its size

  @criterion-01a24289-b693-72e2-b087-6aa43593825e
  # crate: the kessel app
  Scenario: A unit event carries no bytes
    Given a changed file holding a unit spice does not hold
    When kessel's agent loads the build
    Then the event sent for that unit carries none of the unit's bytes

  @criterion-01a24289-b693-72e2-b087-6ab5bdc3cf78
  # crate: the kessel app
  Scenario: A unit the byte store lacks has its bytes written
    Given a changed file holding a unit whose bytes the byte store lacks
    When kessel's agent loads the build
    Then the byte store holds that unit's bytes under its content hash

  @criterion-01a24289-b693-72e2-b087-6acbf5dffbdf
  # crate: the kessel app
  Scenario: The baseline load sends everything
    Given spice holds no build
    When kessel's agent loads the live build
    Then an event is sent for every unit of the build

  @criterion-01a2428e-769f-7a92-ba9a-ad6820514126
  # crate: the kessel app
  Scenario: The check event follows the load's last event
    Given a load whose events rannoch's report shows none of at status 0 or 1 in the load lanes
    When the producer reads rannoch's report
    Then the producer sends the build's check event

  @criterion-01a2428e-769f-7a92-ba9a-ad7dadca49ab
  # crate: the kessel app
  Scenario: No check event while the load's events are pending
    Given a load with an event rannoch's report shows at status 0 or 1 in the load lanes
    When the producer reads rannoch's report
    Then the producer does not send the build's check event

  @criterion-01a24357-7f4a-7911-a950-e39358ada8f7
  # crate: the kessel app
  Scenario: An stb unit event carries its path
    Given a changed string table /resources/en-us/str/abl.stb whose unit spice does not hold
    When kessel's agent loads the build
    Then its unit event carries /resources/en-us/str/abl.stb as its path

  @criterion-01a24357-7f4a-7911-a950-e3aa35d42047
  # crate: the kessel app
  Scenario: A version_txt unit event carries the branch
    Given a version.txt unit spice does not hold
    When kessel's agent loads the build with --branch live
    Then its unit event carries the branch live

  @criterion-01a24357-7f4a-7911-a950-e3b6cc63af0e
  # crate: the kessel app
  Scenario: A file's placements fan out
    Given a changed bucket file holding several objects
    When kessel's agent loads the build
    Then its spice_unit_in event fans out one child event per row

  @criterion-01a24357-7f4a-7911-a950-e3c6b58f7b61
  # crate: the kessel app
  Scenario: Event type numbers are public
    Given the kessel app crate
    When its public items are listed
    Then the event type numbers the producer sends are among them as constants
