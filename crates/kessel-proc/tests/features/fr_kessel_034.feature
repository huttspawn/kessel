# Generated from FR-KESSEL-034 (revision 6). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Every string table read is recorded with its locale and table name, and every entry with its key

  @criterion-01a24289-b7e5-7d90-ad06-700e2caef6a7
  # crate: kessel-proc
  Scenario: A root table's locale and name are recorded
    Given the string table /resources/en-us/str/abl.stb
    When read_stb reads it
    Then spice_stb records its locale as en-us and its table name as str.abl

  @criterion-01a24289-b7e5-7d90-ad06-701cb750618d
  # crate: kessel-proc
  Scenario: A nested table's name keeps its path
    Given the string table /resources/en-us/str/abl/player/mount.stb from the live install
    When read_stb reads it
    Then spice_stb records its table name as str.abl.player.mount

  @criterion-01a24289-b7e5-7d90-ad06-702c4d213a54
  # crate: kessel-proc
  Scenario: Each entry is recorded
    Given a string table holding entries
    When read_stb reads it
    Then spice_string holds one row per entry with its id1, id2, flags, version and text

  @criterion-01a24289-b7e5-7d90-ad06-7032ee9dd3e0
  # crate: kessel-proc
  Scenario: Both entries of a key are kept
    Given a conversation table whose key holds the spoken line 'Fear this!' and the wheel option 'Do I look afraid? [Strike him]'
    When read_stb reads it
    Then spice_string holds both entries under that key, with kinds 0x41 and 0x50

  @criterion-01a2428e-7850-7881-aca6-295e6f7d677c
  # crate: kessel-proc
  Scenario: An entry's kind is its flags' low byte
    Given an entry of pc/title.stb whose flags' low byte is 0x46
    When read_stb reads it
    Then spice_string records its kind as 0x46

  @criterion-01a24309-6f7b-7c91-a37e-8f2bb8dd77e2
  # crate: kessel-proc
  Scenario: A table's path is its path part
    Given the string table /resources/en-us/str/abl/player/mount.stb from the live install
    When read_stb reads it
    Then spice_stb records its path as abl/player/mount
