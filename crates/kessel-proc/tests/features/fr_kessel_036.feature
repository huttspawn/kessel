# Generated from FR-KESSEL-036 (revision 5). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Each build's prototype registry, bucket list and version file are recorded

  @criterion-01a24289-b882-7f41-8142-85939d9b84de
  # crate: kessel-proc
  Scenario: A registered prototype is recorded
    Given the build's prototypes.info
    When read_pinf reads it
    Then spice_prototype holds each record's GUID, read big-endian, with its flag

  @criterion-01a24289-b882-7f41-8142-85aa5da4ac9c
  # crate: kessel-proc
  Scenario: A listed bucket is recorded
    Given the build's buckets.info
    When read_pbck reads it
    Then spice_bucket_listed holds each bucket name at its position

  @criterion-01a24289-b882-7f41-8142-85b941da81f2
  # crate: kessel-proc
  Scenario: The build's version is recorded
    Given the live install's version.txt, holding apesVersion=3106.1.2, codeChangelist=1078953 and dbVersion=20261107163121
    When read_version reads it
    Then spice_build records apes_version 3106.1.2, code_changelist 1078953 and db_version 20261107163121

  @criterion-01a24309-7030-77a1-88ee-1c6e76725882
  # crate: kessel-proc
  Scenario: buckets.info is read to its D3
    Given the live install's buckets.info, whose count is C9 03 E5
    When read_pbck reads it
    Then spice_bucket_listed holds 997 names

  @criterion-01a24309-7030-77a1-88ee-1c7c382873cd
  # crate: kessel-proc
  Scenario: prototypes.info is read to its D3
    Given the live install's prototypes.info
    When read_pinf reads it
    Then spice_prototype holds as many records as the GOM-number count after its header gives
