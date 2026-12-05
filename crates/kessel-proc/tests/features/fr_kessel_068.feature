# Generated from FR-KESSEL-068 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_clo decodes a cloth file to its header, name table and simulated nodes

  @criterion-01a242e5-4914-7f02-874e-b2912225922e
  # crate: kessel-proc (its clo module)
  Scenario: A cloth file's header is a record of its tree.
    Given a version-3 .clo file from the live install
    When read_clo decodes it
    Then its tree holds its header as a record

  @criterion-01a242e5-4914-7f02-874e-b2a6ccf50583
  # crate: kessel-proc (its clo module)
  Scenario: Each 32-byte name of a version-3 cloth file's name table is a fact.
    Given a version-3 .clo file from the live install
    When read_clo decodes it
    Then its tree holds as many names as the count at 0x38 gives

  @criterion-01a242e5-4914-7f02-874e-b2be02587d80
  # crate: kessel-proc (its clo module)
  Scenario: Each simulated node of a version-3 cloth file is a record.
    Given a version-3 .clo file from the live install
    When read_clo decodes it
    Then its tree holds one record per 96-byte node record

  @criterion-01a242e5-4914-7f02-874e-b2c962415861
  # crate: kessel-proc (its clo module)
  Scenario: A version 1 or 2 cloth file is recorded with its bytes unread.
    Given a version 1 .clo file from the live install
    When read_clo decodes it
    Then spice_decode records its bytes unread
