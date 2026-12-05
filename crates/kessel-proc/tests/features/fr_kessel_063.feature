# Generated from FR-KESSEL-063 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_acb decodes a voice-over container to a record per entry

  @criterion-01a242e5-4761-7af1-9703-e2891fc40682
  # crate: kessel-proc (its acb module)
  Scenario: Each entry of an .acb is a record of its name, size and offset.
    Given a voice-over .acb from the live install
    When read_acb decodes it
    Then its tree holds a record per entry, each with its name, its size and its offset
