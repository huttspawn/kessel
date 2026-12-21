# Generated from FR-KESSEL-029 (revision 12). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) and the 8.0 PTS install (~/swtor-pts/Assets) on 2026-12-04;
# live version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121;
# PTS version.txt: apesVersion=2676.25.0, codeChangelist=1079511, dbVersion=20250326000554.
# tests/fixtures/mixed/, cut from the live install on 2026-12-20: its version.txt: apesVersion=3127.1.1, codeChangelist=1079924, dbVersion=20261211021423.
Feature: Each changed or new file is cut into units, each recorded with where it sits

  @criterion-01a24289-b642-7012-b8ea-2141d4df8471
  # crate: the kessel app
  Scenario: A bucket object is a unit placed at its byte offset
    Given a bucket file the build holds
    When the producer cuts its units
    Then each object in it is a spice_unit of kind object placed by spice_unit_in at its byte offset in that file

  @criterion-01a24289-b642-7012-b8ea-21592037918d
  # crate: the kessel app
  Scenario: A file that is one unit sits at position 0
    Given the string table /resources/en-us/str/abl.stb
    When the producer cuts its units
    Then spice_unit_in places its one unit at position 0

  @criterion-01a24289-b642-7012-b8ea-2168a0a16668
  # crate: the kessel app
  Scenario: A unit's kind and size are recorded
    Given the string table /resources/en-us/str/abl.stb
    When the load runs its decode flows
    Then spice_unit holds its unit once, with kind stb and the unit's size

  @criterion-01a24289-b642-7012-b8ea-2170c6ca6e7a
  # crate: the kessel app
  Scenario: A unit no decoder gives a tree to has no tree
    Given a fixture assets directory cut from the live install holding buckets.info
    When kessel's agent loads it
    Then buckets.info's spice_unit row holds its size and no tree

  @criterion-01a24289-b642-7012-b8ea-21805177ed9f
  # crate: the kessel app
  Scenario: An object with bytes between its name and payload is cut whole
    Given a bucket object whose FQN's NUL is followed by '00 00' before its payload
    When the producer cuts its units
    Then the object's unit holds its whole payload

  @criterion-01a24289-b642-7012-b8ea-219f653eee67
  # crate: the kessel app
  Scenario: A decimal-guid object is cut whole
    Given a bucket object whose FQN is followed by its GUID in decimal, such as '16140962172503595855', before its payload
    When the producer cuts its units
    Then the object's unit holds its whole payload

  @criterion-01a24289-b642-7012-b8ea-21ac88fcd276
  # crate: the kessel app
  Scenario: An object with a description string is cut whole
    Given a bucket object with a description string between its FQN's NUL and its payload
    When the producer cuts its units
    Then the object's unit holds its whole payload

  @criterion-01a24289-b642-7012-b8ea-21b2af3f7a0d
  # crate: the kessel app
  Scenario: An object the footer chain lands inside is cut from its true start
    Given a bucket in which the footer chain lands inside an object's preamble
    When the producer cuts its units
    Then that object's unit starts at its true start and holds its whole FQN

  @criterion-01a24289-b642-7012-b8ea-21caf716db0b
  # crate: the kessel app
  Scenario: An object the footer chain skips is still cut
    Given a bucket in which the footer chain jumps past an object
    When the producer cuts its units
    Then that object is cut as a unit

  @criterion-01a24289-b642-7012-b8ea-21daaf3962a6
  # crate: the kessel app
  Scenario: The object after a very large object is cut whole
    Given a bucket holding pcsSliderDataTablePrototype and the object that follows it
    When the producer cuts its units
    Then the object that follows it is cut as a unit with its whole FQN

  @criterion-01a24289-b642-7012-b8ea-21e0c400aacb
  # crate: the kessel app
  Scenario: An uncompressed object with class ids is cut to its true end
    Given an uncompressed bucket object that carries class ids
    When the producer cuts its units
    Then the object's unit ends at hdr[36] + length - 8 from its header start

  @criterion-01a24289-b642-7012-b8ea-21f772869b1c
  # crate: the kessel app
  Scenario: Text inside a payload is not an object
    Given a synthetic stored bucket whose uncompressed payload holds printable text that does not start with a letter or digit, because no stored payload in the live install holds such text
    When the producer cuts its units
    Then no unit is cut from that text

  @criterion-01a2428e-7632-7a33-9739-66a87b56e266
  # crate: the kessel app
  Scenario: A bucket is known by its magic
    Given an archive file whose bytes start with PBUK
    When the producer reads it
    Then it is cut into units of kind object

  @criterion-01a2428e-7632-7a33-9739-66b8e74d4841
  # crate: the kessel app
  Scenario: A conversation is known by its magic
    Given an archive file whose bytes start with PROT
    When the producer reads it
    Then it is one unit of kind node

  @criterion-01a2428e-7632-7a33-9739-66c111ee4da7
  # crate: the kessel app
  Scenario: The prototype registry is known by its magic
    Given an archive file whose bytes start with PINF
    When the producer reads it
    Then it is one unit of kind prototypes_info

  @criterion-01a2428e-7632-7a33-9739-66d4a1c29099
  # crate: the kessel app
  Scenario: The bucket list is known by its magic
    Given an archive file whose bytes start with PBCK
    When the producer reads it
    Then it is one unit of kind buckets_info

  @criterion-01a2428e-7632-7a33-9739-66ec4efba006
  # crate: the kessel app
  Scenario: client.gom is known by its fixed path
    Given the archive entry whose key is the lookup3 of /resources/systemgenerated/client.gom
    When the producer reads it
    Then it is one unit of kind client_gom

  @criterion-01a2428e-7632-7a33-9739-66f8ac9d6d07
  # crate: the kessel app
  Scenario: version.txt is known by its fixed path
    Given the archive entry whose key is the lookup3 of /resources/version.txt
    When the producer reads it
    Then it is one unit of kind version_txt

  @criterion-01a2428e-7632-7a33-9739-670ef4159e56
  # crate: the kessel app
  Scenario: A listed string table is known by the manifest
    Given a table name that the live /resources/gamedata/str/stb.manifest lists and the build holds
    When the producer reads the entry whose key is the lookup3 of /resources/en-us/str/<the name after str., dots as slashes>.stb
    Then it is one unit of kind stb

  @criterion-01a2428e-7632-7a33-9739-671e3f8ab1e1
  # crate: the kessel app
  Scenario: A dialogue table is known from its conversation
    Given a conversation's FQN and the dialogue table path derived from it for a locale the build ships
    When the producer reads the entry whose key is that path's lookup3
    Then it is one unit of kind stb

  @criterion-01a2428e-7632-7a33-9739-67215cbf1283
  # crate: the kessel app
  Scenario: A file of no kind kessel reads is not read
    Given a fixture assets directory cut from the live install holding a file of no kind kessel reads
    When kessel's agent loads it
    Then the producer sent no read event for that file, and spice holds no spice_file row and no unit for it

  @criterion-01a24290-3b97-7741-9513-427ab7340d1b
  # crate: the kessel app
  Scenario: Dialogue paths are derived for each shipped locale
    Given a build that ships en-us and fr-fr string archives
    When the producer derives a conversation's dialogue table paths
    Then it derives one path for en-us and one for fr-fr

  @criterion-01a24290-3b97-7741-9513-428b1e961a7f
  # crate: the kessel app
  Scenario: A derived path the build lacks is not a finding
    Given a conversation whose derived dialogue path for a shipped locale is not in the build
    When kessel's agent loads the build
    Then no finding is recorded for that path

  @criterion-01a24357-7eee-7ac2-b95b-ea9a3db56e88
  # crate: the kessel app
  Scenario: A PTS locale ships by its test archives
    Given the 8.0 PTS install, which holds swtor_test_en-us_*.tor archives
    When the producer finds the locales the build ships
    Then en-us is a shipped locale

  @criterion-01a24357-7eee-7ac2-b95b-eaa3cf7a3ae6
  # crate: the kessel app
  Scenario: A manifest name the build lacks is not recorded
    Given a str.test. name that the live stb.manifest lists and whose table the build lacks
    When the producer reads the manifest
    Then no row and no finding is recorded for that name

  @criterion-01a24357-7eee-7ac2-b95b-eab4e5411873
  # crate: the kessel app
  Scenario: Dialogue paths come from every conversation
    Given a build spice holds and a new build whose .node file is unchanged
    When kessel's agent loads the new build
    Then the producer derives that conversation's dialogue table paths from its PROT header's FQN

  @criterion-01a2437d-ea55-7cc1-a4c6-823480ba60fb
  # crate: the kessel app
  Scenario: A build without stb.manifest still tells its dialogue tables
    Given a build that holds no /resources/gamedata/str/stb.manifest and holds a conversation whose derived dialogue table path for a shipped locale is in the build
    When the producer reads it
    Then the entry at that dialogue table path is one unit of kind stb
