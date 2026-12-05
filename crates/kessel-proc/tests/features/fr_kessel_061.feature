# Generated from FR-KESSEL-061 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_bnk decodes a Wwise bank to its sections, media index, objects and names

  @criterion-01a242e5-46b5-7281-a604-eaf656eacc61
  # crate: kessel-proc (its bnk module)
  Scenario: Each section of a bank is a chunk of its tree, in file order.
    Given a Wwise bank from the live install
    When read_bnk decodes it
    Then its tree holds a chunk per section, in the order the file gives them

  @criterion-01a242e5-46b5-7281-a604-eb0aa08e2113
  # crate: kessel-proc (its bnk module)
  Scenario: BKHD's version and bank id are facts of its chunk.
    Given a Wwise bank from the live install
    When read_bnk decodes it
    Then its BKHD chunk holds the bank version 62 and the bank id

  @criterion-01a242e5-46b5-7281-a604-eb1bd7d73a78
  # crate: kessel-proc (its bnk module)
  Scenario: Each DIDX entry is a record of its media id, offset and size.
    Given a Wwise bank from the live install with a DIDX section
    When read_bnk decodes it
    Then each DIDX entry is a record of its media id, offset and size

  @criterion-01a242e5-46b5-7281-a604-eb22bc83a587
  # crate: kessel-proc (its bnk module)
  Scenario: Each HIRC object is a record of its type and id.
    Given a Wwise bank from the live install with a HIRC section
    When read_bnk decodes it
    Then each HIRC object is a record holding its type and its id

  @criterion-01a242e5-46b5-7281-a604-eb3c9528e1aa
  # crate: kessel-proc (its bnk module)
  Scenario: An Event record holds its action ids.
    Given a Wwise bank from the live install whose HIRC holds an Event
    When read_bnk decodes it
    Then the Event's record holds its action ids

  @criterion-01a242e5-46b5-7281-a604-eb41b3ae0bce
  # crate: kessel-proc (its bnk module)
  Scenario: An Action record holds its type and its target.
    Given a Wwise bank from the live install whose HIRC holds a Play action (type 0x403)
    When read_bnk decodes it
    Then the Action's record holds type 0x403 and its target

  @criterion-01a242e5-46b5-7281-a604-eb5744b959d5
  # crate: kessel-proc (its bnk module)
  Scenario: A Sound record holds its source id and its kind.
    Given a Wwise bank from the live install whose HIRC holds a Sound
    When read_bnk decodes it
    Then the Sound's record holds its source id and whether the source is embedded, prefetch or streamed

  @criterion-01a242e5-46b5-7281-a604-eb6d21ec562d
  # crate: kessel-proc (its bnk module)
  Scenario: The names an STID section gives are facts of its chunk.
    Given a Wwise bank from the live install with an STID section
    When read_bnk decodes it
    Then its STID chunk holds each name the section gives
