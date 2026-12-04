# Generated from FR-KESSEL-032 (revision 12). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: Each distinct decoded tree is stored once as nodes and facts, and each distinct value once

  @criterion-01a24289-b733-7812-aaf8-9906ae760806
  # crate: kessel-proc
  Scenario: A tree is keyed by its canonical bytes
    Given an object unit from the live install
    When decode_stream decodes it
    Then its tree key is the sha256 of its root node's canonical bytes

  @criterion-01a24289-b733-7812-aaf8-99102f3c5d44
  # crate: kessel-proc
  Scenario: Bytes that change without meaning give the same tree
    Given two object units whose bytes differ and whose canonical decodings are the same
    When decode_stream decodes both
    Then both units name the same tree

  @criterion-01a24289-b733-7812-aaf8-992fc0cbc316
  # crate: kessel-proc
  Scenario: A tree spice holds is not stored again
    Given a tree spice already holds
    When decode_stream decodes another unit with that canonical decoding
    Then no spice_node, spice_fact or spice_value row is added

  @criterion-01a24289-b733-7812-aaf8-993d9aef3022
  # crate: kessel-proc
  Scenario: A list inside an object is a node under the root
    Given an object whose field holds a list
    When decode_stream decodes it
    Then spice_node holds a node with tag list whose parent is the root object node

  @criterion-01a24289-b733-7812-aaf8-9944f1849cf8
  # crate: kessel-proc
  Scenario: A field's slot is the running sum of its deltas
    Given an embedded object whose second field's id delta is 1
    When decode_stream decodes it
    Then spice_fact holds its second field under the first field's id plus 1

  @criterion-01a24289-b733-7812-aaf8-995b0ffdcbdb
  # crate: kessel-proc
  Scenario: A list element's slot is its wire index
    Given a list
    When decode_stream decodes it
    Then spice_fact holds each element under the index the wire carries for it

  @criterion-01a24289-b733-7812-aaf8-9964022056d9
  # crate: kessel-proc
  Scenario: A map entry is held at its position with its key
    Given a map whose second entry has key 7
    When decode_stream decodes it
    Then spice_fact holds that entry at slot 1 with its key the spice_value of 7

  @criterion-01a24289-b733-7812-aaf8-99753d77ef13
  # crate: kessel-proc
  Scenario: A tuple's elements keep their positions
    Given a tag 0x18 tuple of three elements in lgcVentures_Prototype
    When decode_stream decodes it
    Then spice_fact holds its elements under slots 1, 2 and 3 of a node with tag tuple

  @criterion-01a24289-b733-7812-aaf8-9981be2a5233
  # crate: kessel-proc
  Scenario: A decoded unit names its tree
    Given an object unit
    When decode_stream decodes it
    Then its spice_unit row and its spice_object row name the tree it decoded to

  @criterion-01a24289-b733-7812-aaf8-999c9be18b21
  # crate: kessel-proc
  Scenario: A scalar is stored once under its canonical hash
    Given two objects from the live install holding the same tag and value
    When decode_stream decodes both
    Then spice_value holds one row for that tag and value, keyed by the sha256 of its canonical bytes

  @criterion-01a24289-b733-7812-aaf8-99a895b8708c
  # crate: kessel-proc
  Scenario: A Vector3 is stored as x, y and z
    Given a field of tag 0x12
    When decode_stream decodes it
    Then its spice_value holds the three little-endian floats as x, y and z

  @criterion-01a24289-b733-7812-aaf8-99b84bdab5fc
  # crate: kessel-proc
  Scenario: A two-byte number is read
    Given a field of tag 0x01 whose value bytes are C9 03 E8
    When decode_stream decodes it
    Then its spice_value holds the int 1000

  @criterion-01a24289-b733-7812-aaf8-99c32342202a
  # crate: kessel-proc
  Scenario: A string is read by its length
    Given a field of tag 0x06
    When decode_stream decodes it
    Then its spice_value holds as text the bytes its length number counts

  @criterion-01a24289-b733-7812-aaf8-99dda59fdb47
  # crate: kessel-proc
  Scenario: A map key of tag 0x00 is signed
    Given a map whose key tag is 0x00
    When decode_stream decodes it
    Then each key is read as a signed number

  @criterion-01a24289-b733-7812-aaf8-99eef9a2d430
  # crate: kessel-proc
  Scenario: A conversation's content is decoded
    Given a conversation whose field stream is empty
    When decode_stream decodes the inner object
    Then its tree holds the GOM object that starts at byte 33 of its content region

  @criterion-01a24289-b733-7812-aaf8-99f5e4bc38d6
  # crate: kessel-proc
  Scenario: An empty field stream decodes to no facts
    Given an object whose header gives a field stream length of 0
    When decode_stream decodes it
    Then its decode succeeds with a tree that holds no facts

  @criterion-01a24289-b733-7812-aaf8-9a0ccd196030
  # crate: kessel-proc
  Scenario: A singleton decodes from its stream start
    Given the singleton itmBudgetedAttributesPrototype from the live install
    When decode_stream decodes it from hdr[36] - hdr[10] of its decompressed payload
    Then it reads one embedded object and the decode ends at its payload's last byte

  @criterion-01a2428e-778f-7bd1-a5bb-3c5465cdfd11
  # crate: kessel-proc
  Scenario: A timer is a node of numbers by position
    Given a field of tag 0x11
    When decode_stream decodes it
    Then spice_node holds a node with tag timer whose first number is the spice_fact at slot 1 and each next number at the next slot

  @criterion-01a24298-b220-7aa3-8941-683acdc277b3
  # crate: kessel-proc
  Scenario Outline: A 0xD0 number
    Given a number whose first byte is 0xD0 in a field read as <read>
    When decode_stream decodes it
    Then its value is <value> and the read continues <after>

      Examples:
        | read     | value         | after                   |
        | unsigned | the next byte | after that next byte    |
        | signed   | 0             | at the byte after 0xD0  |

  @criterion-01a24298-b220-7aa3-8941-6843d8151e4e
  # crate: kessel-proc
  Scenario Outline: A 0xD2 number
    Given a number whose first byte is 0xD2 in a field read as <read>
    When decode_stream decodes it
    Then its value is <value>

    Examples:
      | read     | value                                                     |
      | unsigned | the number the real prefix after 0xD2 begins              |
      | signed   | the ASCII digits counted by the length byte after 0xD2    |

  @criterion-01a24321-f1db-73e3-99bd-404611bfba1b
  # crate: kessel-proc
  Scenario: Nodes are numbered in pre-order
    Given an object from the live install whose field holds a list
    When decode_stream decodes it
    Then the root node is numbered 0 and the list's node is numbered after every node the stream reaches before it

  @criterion-01a24321-f1db-73e3-99bd-405e5c1744d0
  # crate: kessel-proc
  Scenario: A timer's signed numbers take tag 0x102
    Given synthetic 0x11 timer bytes in the HeroTimer layout of 01a1c428-0cc8 claim 31 (state-since, state, a one-byte real-time flag, start, stop, last-fired, fire-rate, elapsed, marker and script), because no object in the live or PTS install holds a timer
    When decode_stream decodes them
    Then each of the timer's signed numbers is a spice_value with tag 0x102

  @criterion-01a24321-f1db-73e3-99bd-40660ede404c
  # crate: kessel-proc
  Scenario: A timer's real-time flag takes tag 0x101
    Given synthetic 0x11 timer bytes in the HeroTimer layout of 01a1c428-0cc8 claim 31 (state-since, state, a one-byte real-time flag, start, stop, last-fired, fire-rate, elapsed, marker and script), because no object in the live or PTS install holds a timer
    When decode_stream decodes them
    Then the timer's one-byte real-time flag is a spice_value with tag 0x101

  @criterion-01a24321-f1db-73e3-99bd-407b6412dd2d
  # crate: kessel-proc
  Scenario: Kind and class id are part of a tree's meaning
    Given two trees with the same facts whose root nodes differ in class id
    When their hashes are computed
    Then the two hashes differ

  @criterion-01a24321-f1db-73e3-99bd-4087281dfb0f
  # crate: kessel-proc
  Scenario: A decode run is recorded under decode_stream
    Given an object unit from the live install
    When decode_stream decodes it
    Then spice_decode holds a row with decoder decode_stream, status ok, and values read equal to the number of facts read

  @criterion-01a2433c-fab1-7192-a291-fd1ff95fde88
  # crate: kessel-proc
  Scenario: A bool keeps its raw byte
    Given a field of tag 0x03 from the live install
    When decode_stream decodes it
    Then its spice_value holds the field's raw byte in int

  @criterion-01a2433c-fab1-7192-a291-fd215824b939
  # crate: kessel-proc
  Scenario: A non-UTF-8 string fails the decode
    Given synthetic object bytes holding a field of tag 0x06 whose bytes are not UTF-8
    When decode_stream decodes them
    Then the decode fails

  @criterion-01a2433c-fab1-7192-a291-fd39ecc64e5c
  # crate: kessel-proc
  Scenario: A failed decode is recorded
    Given synthetic object bytes whose field stream cannot be decoded
    When decode_stream decodes them
    Then spice_decode holds a row with status failed, the error and values read 0

  @criterion-01a2433c-fab1-7192-a291-fd4f5219f4b6
  # crate: the kessel app (the flow documents), with kessel-proc's actions
  Scenario: A failed decode names no tree
    Given synthetic object bytes whose field stream cannot be decoded
    When the object flow stores the decode
    Then its spice_unit and spice_object rows hold tree as the empty text
