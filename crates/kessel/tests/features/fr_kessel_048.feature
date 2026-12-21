# Generated from FR-KESSEL-048 (revision 6). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: The producer tells every other format the client ships by its bytes

  @criterion-01a242e5-434f-7eb0-aee1-2d491b53a613
  # crate: the kessel app
  Scenario: A file a rev 6 kind tells keeps that kind and is not told again as a rev 7 kind.
    Given a file the rev 6 rules tell as a kind
    When the producer tells its kind
    Then it keeps that rev 6 kind
