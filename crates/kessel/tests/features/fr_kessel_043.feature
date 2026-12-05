# Generated from FR-KESSEL-043 (revision 3). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Kessel's agent loads a build with one command that exits when the load and its check have finished

  @criterion-01a2428e-d09b-7430-b77a-608726b0d6f1
  # crate: the kessel app
  Scenario: kessel load loads a build as its branch
    Given an assets directory holding a build
    When kessel's agent runs kessel load on it with --branch live and --valid naming a day
    Then spice_build holds the build with branch live

  @criterion-01a2428e-d09b-7430-b77a-60995c30beaa
  # crate: the kessel app
  Scenario: A finished load exits 0
    Given an assets directory holding a build
    When kessel's agent runs kessel load on it and the load and its check finish
    Then the command exits 0

  @criterion-01a2428e-d09b-7430-b77a-60a63691cf13
  # crate: the kessel app
  Scenario: A finished load prints the check's summary
    Given an assets directory holding a build
    When kessel's agent runs kessel load on it and the load and its check finish
    Then the command prints the summary of the build's check

  @criterion-01a2428e-d09b-7430-b77a-60b8f30e4684
  # crate: the kessel app
  Scenario: A check that finds something missing is not a failure
    Given an assets directory holding a build whose check will list a missing prototype
    When kessel's agent runs kessel load on it and the load and its check finish
    Then the command exits 0

  @criterion-01a2428e-d09b-7430-b77a-60c82baaa729
  # crate: the kessel app
  Scenario: A load that cannot finish exits non-zero
    Given a load that cannot finish
    When kessel's agent runs kessel load
    Then the command exits non-zero

  @criterion-01a2428e-d09b-7430-b77a-60d20971eb64
  # crate: the kessel app
  Scenario: A load that cannot finish says why in one line
    Given a load that cannot finish
    When kessel's agent runs kessel load
    Then stderr holds a one-line reason
