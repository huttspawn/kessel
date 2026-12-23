# Generated from FR-KESSEL-043 (revision 6). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) and the 8.0 PTS install (~/swtor-pts/Assets) on 2026-12-04;
# live version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121;
# PTS version.txt: apesVersion=2676.25.0, codeChangelist=1079511, dbVersion=20250326000554.
Feature: Kessel's agent loads a build with one command that exits when the load and its check have finished

  @criterion-01a2428e-d09b-7430-b77a-60b8f30e4684
  # crate: the kessel app
  Scenario: A load that misses something says so, and still finishes
    Given an assets directory holding a build whose check will list a missing prototype
    When kessel's agent runs kessel load on it and the load and its check finish
    Then the command exits 0
    And it prints the summary of the build's check, which counts the missing prototype

  @criterion-01a2428e-d09b-7430-b77a-60d20971eb64
  # crate: the kessel app
  Scenario: A load that cannot finish says why in one line
    Given a load that cannot finish
    When kessel's agent runs kessel load
    Then the command exits non-zero
    And stderr holds a one-line reason

  @criterion-01a29b7c-5624-7cc7-9520-bdf19dccd4d9
  # crate: the kessel app
  Scenario: An older build is refused
    Given a store that holds a live build of 2026-12-15
    When kessel's agent runs kessel load on another build with --branch live --valid 2026-11-18
    Then the command exits non-zero with a one-line reason that names the newer build
    And the store holds nothing of the build refused

  @criterion-01a29b83-e05f-7a15-9815-4b5a56860fc0
  # crate: the kessel app
  Scenario: A PTS build with no live build to stand beside is refused
    Given a store that holds a live build of 2026-12-15 and no other
    When kessel's agent runs kessel load on a PTS build with --branch pts --valid 2026-11-26
    Then the command exits non-zero with a one-line reason that says no live build of that day or earlier is held
    And the store holds nothing of the PTS build
