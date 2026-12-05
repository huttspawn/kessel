# Generated from FR-KESSEL-051 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Every load's check counts, per kind, files told against units decoded, bytes unread, and the files no kind matched

  @criterion-01a242e5-43f5-79b1-8f61-c590ea9901ee
  # crate: kessel-proc
  Scenario: The check records, per kind, the files told as expected and the units decoded as found.
    Given a loaded build with files told as dds
    When the check runs
    Then spice_check records for kind dds the number of files told as expected and the number of units decoded as found

  @criterion-01a242e5-43f5-79b1-8f61-c5acc2c29b22
  # crate: kessel-proc
  Scenario: A told unit that did not decode is listed as missing in its kind's check.
    Given a loaded build with a unit told as facefx that did not decode
    When the check runs
    Then that unit is listed as missing in the facefx check

  @criterion-01a242e5-43f5-79b1-8f61-c5b8a40a17e7
  # crate: kessel-proc
  Scenario: The check records each kind's bytes unread.
    Given a loaded build whose clo units recorded bytes unread
    When the check runs
    Then spice_check records the clo kind's bytes unread
