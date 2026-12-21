# Generated from FR-KESSEL-028 (revision 14). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) and the 8.0 PTS install (~/swtor-pts/Assets) on 2026-12-04;
# live version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121;
# PTS version.txt: apesVersion=2676.25.0, codeChangelist=1079511, dbVersion=20250326000554.
# tests/fixtures/mixed/ and tests/fixtures/chain/, cut from the live install on 2026-12-20: its version.txt: apesVersion=3127.1.1, codeChangelist=1079924, dbVersion=20261211021423.
Feature: Each load records the build, every archive and every archive entry

  @criterion-01a24289-b5fe-7d72-8e12-32a929429788
  # crate: the kessel app
  Scenario: Every archive entry has a spice_file row
    Given an archive of the build
    When kessel's agent loads the build
    Then spice_file holds one row for each entry of that archive, with its crc32, compression flag, packed size and size

  @criterion-01a24289-b5fe-7d72-8e12-32ba3668235f
  # crate: the kessel app
  Scenario: An archive's file tables and file count are recorded as read
    Given an archive of the build
    When kessel's agent loads the build
    Then spice_archive records the archive with the file-table count and the file count its header gives

  @criterion-01a24289-b5fe-7d72-8e12-32cad4883352
  # crate: the kessel app
  Scenario: The build's branch is recorded
    Given the 8.0 PTS install
    When kessel's agent loads it as a PTS build
    Then spice_build records the build's branch as pts

  @criterion-01a24289-b5fe-7d72-8e12-32d3735bccad
  # crate: the kessel app
  Scenario: A file spice reads carries the sha256 of its decompressed bytes
    Given the archive entry for /resources/en-us/str/abl.stb
    When kessel's agent loads the build
    Then its spice_file content is the sha256 of the entry's decompressed bytes

  @criterion-01a24289-b5fe-7d72-8e12-32e5db7b415b
  # crate: the kessel app
  Scenario: A file no kind matches is not recorded
    Given the archive entry for /resources/global.dep, which no kind matches
    When kessel's agent loads the build
    Then spice holds no spice_file row for it

  @criterion-01a24289-b5fe-7d72-8e12-32fa27ba8931
  # crate: the kessel app
  Scenario: A flag-1 entry with the zstd magic is read as Zstandard
    Given an archive entry with compression flag 1 whose data starts with 28 B5 2F FD
    When the producer reads the entry
    Then the entry is decompressed as Zstandard

  @criterion-01a24289-b5fe-7d72-8e12-33051e5c32c0
  # crate: the kessel app
  Scenario: A flag-1 entry without the zstd magic is read as zlib
    Given synthetic archive entry bytes with compression flag 1 whose data is zlib and does not start with 28 B5 2F FD, because neither install holds a zlib entry
    When the producer reads the entry
    Then the entry is decompressed as zlib

  @criterion-01a24289-b5fe-7d72-8e12-33185c1ef9e6
  # crate: the kessel app
  Scenario: A flag-0 entry is read as stored
    Given an archive entry with compression flag 0
    When the producer reads the entry
    Then the entry's bytes are its stored bytes

  @criterion-01a2428e-75cb-7922-95fa-61dc7f7013ef
  # crate: the kessel app
  Scenario: A build is named by its branch and version
    Given the live install, whose version.txt holds apesVersion=3106.1.2, codeChangelist=1078953 and dbVersion=20261107163121
    When kessel's agent loads it with --branch live
    Then spice_build records the build as live:1078953:20261107163121

  @criterion-01a2428e-75cb-7922-95fa-61e8969bb02c
  # crate: the kessel app
  Scenario: The build's valid time is the start of the day the operator gives
    Given an install
    When kessel's agent loads it with --valid naming a day
    Then spice_build's valid_ms is 00:00 UTC of that day

  @criterion-01a2428e-75cb-7922-95fa-61fa1f2a7231
  # crate: the kessel app
  Scenario: A live build's Steam build id comes from its appmanifest
    Given an assets directory whose real path's <assets>/../../../appmanifest_1286830.acf gives buildid 25812320
    When kessel's agent loads it with --branch live
    Then spice_build records steam_buildid 25812320

  @criterion-01a2428e-75cb-7922-95fa-620fa6d745cc
  # crate: the kessel app
  Scenario: No appmanifest gives no Steam build id
    Given an assets directory whose real path has no appmanifest_<app>.acf at <assets>/../../../ for the branch's app
    When kessel's agent loads it
    Then spice_build records no steam_buildid

  @criterion-01a24290-3b36-7b31-b7e7-6c1a0a7dae9c
  # crate: the kessel app
  Scenario: A PTS build's Steam build id comes from the PTS appmanifest
    Given an assets directory whose real path's <assets>/../../../appmanifest_1433120.acf gives a buildid
    When kessel's agent loads it with --branch pts
    Then spice_build records that buildid as steam_buildid

  @criterion-01a24357-7e97-7dd2-a5bd-59b7097ee07a
  # crate: the kessel app
  Scenario: An archive is named by its file name
    Given an archive of the live install
    When kessel's agent loads the build
    Then spice_archive holds a row whose archive is that archive's file name

  @criterion-01a24357-7e97-7dd2-a5bd-59ca91528987
  # crate: the kessel app
  Scenario: The producer sends the whole build row
    Given the live install
    When kessel's agent loads it with --branch live and --valid naming a day
    Then the producer sends one spice_build event holding build, branch, valid_ms, apes_version, code_changelist, db_version and steam_buildid

  @criterion-01a24357-7e97-7dd2-a5bd-59d0731947b0
  # crate: the kessel app
  Scenario: The build row comes from the build event alone
    Given a fixture assets directory cut from the live install holding version.txt
    When kessel's agent loads it
    Then spice_build holds one row for the build, the one the producer sent, and version.txt's read wrote none

  @criterion-01a24357-7e97-7dd2-a5bd-59ec079f2507
  # crate: the kessel app
  Scenario: A build is sent as one build event and one read event per entry it reads
    Given a fixture assets directory cut from the live install holding version.txt, one bucket file and one file of no kind kessel reads
    When kessel's agent loads it
    Then the producer sent one build event, holding the spice_build row and the archive's spice_archive row, and one read event for version.txt and one for the bucket file
    And no event for the file of no kind kessel reads

  @criterion-01a2437d-e9fa-7270-98e8-fc7d7afe860f
  # crate: the kessel app
  Scenario: Every table of the chain is read whatever the header says
    Given an archive of the live install whose header misstates the length of its file-table chain
    When kessel's agent loads the build
    Then spice_file holds a row for every entry kessel reads in every table of that archive's chain
