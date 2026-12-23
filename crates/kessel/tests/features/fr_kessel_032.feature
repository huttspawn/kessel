# Generated from FR-KESSEL-032 (revision 15). Do not hand-edit.
# Fixtures: tests/fixtures/27318942_tython/, cut from the live 8.0 build 27318942 (~/swtor/builds/27318942/Assets) on 2026-12-21;
# its version.txt: apesVersion=3127.1.0, codeChangelist=1079829, dbVersion=20261211021423.
Feature: Each distinct decoded tree is stored once as nodes and facts, and each distinct value once, each named by an integer

  @criterion-01a29b7c-561b-77f8-a630-96252c2ad9b3
  # crate: the kessel app
  Scenario: A load that was stopped ends as one that was not
    Given a fixture cut from the live 8.0 build 27318942, one store whose load of it was stopped after some of its files, and one empty store
    When kessel's agent runs kessel load on the fixture with each store
    Then both stores hold the same trees, nodes, facts and values, compared by their sha256s and their field and class ids
