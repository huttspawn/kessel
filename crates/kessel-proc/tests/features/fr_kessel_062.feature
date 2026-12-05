# Generated from FR-KESSEL-062 (revision 4). Do not hand-edit.
# Fixtures: tests/fixtures/, cut from the live install (~/swtor/Assets) on 2026-12-04;
# its version.txt: apesVersion=3106.1.2, codeChangelist=1078953, dbVersion=20261107163121.
Feature: read_wem decodes a sound to its RIFF chunks and format, and keeps its audio as a buffer

  @criterion-01a242e5-470e-74b2-87cf-c7753e744e95
  # crate: kessel-proc (its wem module)
  Scenario: Each RIFF chunk of a wem is a chunk of its tree, in file order.
    Given a streamed .wem from the live install
    When read_wem decodes it
    Then its tree holds a chunk per RIFF chunk, in file order

  @criterion-01a242e5-470e-74b2-87cf-c789708eb497
  # crate: kessel-proc (its wem module)
  Scenario: A wem's fmt format tag is a fact of its fmt chunk.
    Given a streamed .wem from the live install with fmt tag 0xFFFF
    When read_wem decodes it
    Then its fmt chunk holds the format tag 0xFFFF

  @criterion-01a242e5-470e-74b2-87cf-c794fc86658b
  # crate: kessel-proc (its wem module)
  Scenario: A 0xFFFF wem's vorb fields are facts of its fmt chunk.
    Given a streamed .wem from the live install with fmt tag 0xFFFF
    When read_wem decodes it
    Then its fmt chunk holds the vorb block's sample count, seek table size, first audio packet, codebook hash and blocksize exponents

  @criterion-01a242e5-470e-74b2-87cf-c7a6e05208bd
  # crate: kessel-proc (its wem module)
  Scenario: A wem's audio data is a buffer whose offset and size are facts of its tree.
    Given a streamed .wem from the live install
    When read_wem decodes it
    Then its audio data's offset and size are facts of its tree

  @criterion-01a242e5-470e-74b2-87cf-c7b9b7a714e0
  # crate: kessel-proc (its wem module)
  Scenario: A wem cut from an .acb decodes as a wem file does.
    Given a wem unit cut from a voice-over .acb of the live install
    When read_wem decodes it
    Then its tree holds a chunk per RIFF chunk and its fmt chunk's format tag
