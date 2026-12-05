# Generated from FR-KESSEL-051 (revision 4). Do not hand-edit.
Feature: Every load's check counts, per kind, files told against units decoded, bytes unread, and the files no kind matched

  @criterion-01a242e5-43f5-79b1-8f61-c590ea9901ee
  # crate: kessel-proc
  Scenario: The check records, per kind, the files told as expected and the units decoded as found.
    Given a loaded build with files told as dds
    When the check runs
    Then spice_check records for kind dds the number of files told as expected and the number of units decoded as found
