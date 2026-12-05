# Generated from FR-KESSEL-041 (revision 3). Do not hand-edit.
Feature: Loads run on rannoch as built, with the load lanes' events trimmed and not logged

  @criterion-01a24289-ba3c-7b60-802f-da8873ddfd0b
  # crate: the kessel app
  Scenario: Load lanes use the shipped settings
    Given kessel's load lanes
    When their configuration is read
    Then they run with 8 MB and 20 ms, rannoch's shipped lane settings

  @criterion-01a24289-ba3c-7b60-802f-da984951037d
  # crate: the kessel app
  Scenario: Load lanes trim their events
    Given kessel's load lanes
    When their configuration is read
    Then events_trim is on

  @criterion-01a24289-ba3c-7b60-802f-daa0adb38cb2
  # crate: the kessel app
  Scenario: Load lanes keep no events log
    Given kessel's load lanes
    When their configuration is read
    Then events_log is off
