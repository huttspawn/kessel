# Generated from FR-KESSEL-031 (revision 7). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Every GOM object is recorded with its header facts, its mixed-in classes and each decode run

  @criterion-01a24289-b6e3-7183-9a0f-f92e4302928a
  # crate: kessel-proc
  Scenario: An object is recorded with its GUID and FQN
    Given a bucket object
    When read_header reads it
    Then spice_object holds the GUID from its header's first 8 bytes, read little-endian, and its FQN

  @criterion-01a24289-b6e3-7183-9a0f-f933b3a84953
  # crate: kessel-proc
  Scenario: A dotted FQN's first segment is its kind
    Given the bucket object abl.sith_warrior.ravage from the live install
    When read_header reads it
    Then spice_object records its kind as abl

  @criterion-01a24289-b6e3-7183-9a0f-f94549364c06
  # crate: kessel-proc
  Scenario: A dotless name is a singleton
    Given the bucket object itmRatingTablePrototype
    When read_header reads it
    Then spice_object records its kind as singleton

  @criterion-01a24289-b6e3-7183-9a0f-f956df89d585
  # crate: kessel-proc
  Scenario: A decimal-guid object's layout is recorded
    Given a bucket object from the live install whose bytes between its name's NUL and its payload start (hdr[10] - 8) are digits then 00
    When read_header reads it
    Then spice_object records its layout as decimal-guid

  @criterion-01a24289-b6e3-7183-9a0f-f96e69715fd5
  # crate: kessel-proc
  Scenario: A conversation is recorded from its PROT header
    Given a .node file under /resources/systemgenerated/prototypes/
    When read_prot reads it
    Then spice_object records it with layout prot and the GUID and FQN its PROT header gives

  @criterion-01a24289-b6e3-7183-9a0f-f97ba05c7c71
  # crate: kessel-proc
  Scenario: The payload flag is recorded
    Given a bucket object whose header byte 8 is 0x0F
    When read_header reads it
    Then spice_object records its payload flag as 0x0F

  @criterion-01a24289-b6e3-7183-9a0f-f9861e3d1fa5
  # crate: kessel-proc
  Scenario: The template id is recorded
    Given a bucket object
    When read_header reads it
    Then spice_object records its template id from header bytes 16-23

  @criterion-01a24289-b6e3-7183-9a0f-f993471080bf
  # crate: kessel-proc
  Scenario: The stream class id and field count are recorded
    Given a bucket object from the live install whose stream is not empty
    When read_header reads it
    Then spice_object records as its stream class id and field count the two GOM numbers at hdr[36] - hdr[10] of its payload

  @criterion-01a24289-b6e3-7183-9a0f-f9a96ce9f2ca
  # crate: kessel-proc
  Scenario: A GUID that folds from its FQN is proved
    Given a bucket object whose GUID equals the fold of the FNV-1a 64 of its uppercased FQN
    When read_header reads it
    Then spice_object records guid_proved as true

  @criterion-01a24289-b6e3-7183-9a0f-f9bab7103761
  # crate: kessel-proc
  Scenario: A GUID that does not fold from its FQN is not proved
    Given synthetic object header bytes whose GUID is not the fold of the FNV-1a 64 of its uppercased FQN
    When read_header reads them
    Then spice_object records guid_proved as false

  @criterion-01a24289-b6e3-7183-9a0f-f9ca7ac129ce
  # crate: kessel-proc
  Scenario: Mixed-in class ids are recorded in order
    Given a bucket object from the live install whose header counts one glommed class id at hdr[28]
    When read_header reads it
    Then spice_object_class holds the u64 little-endian at hdr[30] - hdr[10] at its position

  @criterion-01a24289-b6e3-7183-9a0f-f9d5939d8ca9
  # crate: kessel-proc
  Scenario: A mixed-in class id that is not 0x40-prefixed is kept
    Given a vendor_guild_registrar object whose glommed class id is 0x8000000967453DBA
    When read_header reads it
    Then spice_object_class holds 0x8000000967453DBA

  @criterion-01a24289-b6e3-7183-9a0f-f9e6170e80db
  # crate: kessel-proc
  Scenario: A decode run is recorded
    Given an object unit
    When it is decoded
    Then spice_decode holds a row for that unit and decoder with its status and the number of values read

  @criterion-01a24289-b6e3-7183-9a0f-f9f8c745b480
  # crate: kessel-proc
  Scenario: A failed decode run is recorded with its error
    Given an object unit whose field stream cannot be decoded
    When it is decoded
    Then spice_decode holds a row for that unit and decoder with a failed status and its error

  @criterion-01a2428e-7722-7f51-a98a-48b9d8842fe8
  # crate: kessel-proc
  Scenario: A described object's layout is recorded
    Given a bucket object from the live install whose bytes between its name's NUL and its payload start (hdr[10] - 8) are text other than digits, then 00
    When read_header reads it
    Then spice_object records its layout as described

  @criterion-01a2428e-7722-7f51-a98a-48c8e5f171fd
  # crate: kessel-proc
  Scenario: A plain object's layout is recorded
    Given a bucket object from the live install whose bytes between its name's NUL and its payload start (hdr[10] - 8) are one 00
    When read_header reads it
    Then spice_object records its layout as plain

  @criterion-01a24309-6f18-7b10-8218-d46135f021b5
  # crate: kessel-proc
  Scenario: An empty stream records no stream class id or field count
    Given a bucket object from the live install whose hdr[32] is 0
    When read_header reads it
    Then spice_object records its stream class id and field count as null

  @criterion-01a24309-6f18-7b10-8218-d47b433f6a33
  # crate: kessel-proc
  Scenario: A conversation records only what its PROT header proves
    Given a .node file from the live install under /resources/systemgenerated/prototypes/
    When read_prot reads it
    Then spice_object records its payload flag, template id, stream class id and field count as null
