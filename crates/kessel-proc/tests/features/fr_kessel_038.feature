# Generated from FR-KESSEL-038 (revision 6). Do not hand-edit.
Feature: Every load checks itself against the client's registers and records what it did not read

  @criterion-01a24289-b926-7980-822d-7f8b4fe2c811
  # crate: kessel-proc
  Scenario: An unread registered prototype is missing
    Given a build whose prototypes.info registers a GUID whose object the load did not read
    When the build's check runs
    Then spice_check holds a prototypes row whose subject is that GUID in decimal, with expected 1, found 0 and missing 1

  @criterion-01a24289-b926-7980-822d-7f983328f0dc
  # crate: kessel-proc
  Scenario: The prototypes check counts registered and read
    Given a loaded build
    When the build's check runs
    Then spice_check's prototypes row of subject 'all' holds the registered count as expected, the read count as found and their difference as missing

  @criterion-01a24289-b926-7980-822d-7faee46a23cc
  # crate: kessel-proc
  Scenario: An unread listed bucket is missing
    Given a build whose buckets.info lists a bucket the load did not read
    When the build's check runs
    Then spice_check holds a buckets row whose subject is that bucket's name, with expected 1, found 0 and missing 1

  @criterion-01a24289-b926-7980-822d-7fb4902974b4
  # crate: kessel-proc
  Scenario: Objects per kind are compared with the branch's previous build
    Given a build loaded after another build of the same branch
    When the build's check runs
    Then spice_check holds, for each kind as subject, the previous build's object count as expected, this build's as found, and max(0, expected - found) as missing

  @criterion-01a24289-b926-7980-822d-7fc4bacf31b6
  # crate: kessel-proc
  Scenario: Unresolved GUID references are counted
    Given a loaded build holding a 0x01 value whose top 16 bits are 0xE000 and which no spice_object of the build holds as its guid
    When the build's check runs
    Then spice_check's unresolved_refs row of subject guid counts it as missing

  @criterion-01a24289-b926-7980-822d-7fd59abbe3f1
  # crate: kessel-proc
  Scenario: GUID proof failures are listed
    Given a loaded build holding an object whose guid_proved is false
    When the build's check runs
    Then spice_check holds a guid_proved row whose subject is that object's GUID in decimal

  @criterion-01a24289-b926-7980-822d-7fe02e027e62
  # crate: kessel-proc
  Scenario: Decode errors are counted by kind
    Given a loaded build holding an object whose decode failed
    When the build's check runs
    Then spice_check's decode_errors row for its kind counts it as missing, with the kind's units as expected and those decoded ok as found

  @criterion-01a2428e-79d6-7593-ab01-16d49422d10a
  # crate: kessel-proc
  Scenario: A branch's first build has no previous build
    Given the first build loaded on a branch
    When the build's check runs
    Then spice_check holds one objects-per-kind row, subject '(no previous build)', with found its object total and expected and missing null

  @criterion-01a24321-f288-70e0-8a9f-40e181be3f0e
  # crate: kessel-proc
  Scenario: The buckets check counts listed and read
    Given a loaded build
    When the build's check runs
    Then spice_check's buckets row of subject 'all' holds the listed count as expected, the read count as found and their difference as missing

  @criterion-01a24321-f288-70e0-8a9f-40f0c86d5221
  # crate: kessel-proc
  Scenario: A listed bucket is read by its key and units
    Given a build whose spice_file holds the lookup3 key of /resources/systemgenerated/buckets/<name> for a listed bucket, with spice_unit_in rows for that file's content
    When the build's check runs
    Then that bucket is not listed as missing

  @criterion-01a24321-f288-70e0-8a9f-4104c7e815ae
  # crate: kessel-proc
  Scenario: The previous build is the latest earlier build on the branch
    Given three builds of one branch with valid_ms in increasing order
    When the third build's check runs
    Then its objects-per-kind expected counts are the second build's

  @criterion-01a24321-f288-70e0-8a9f-4117141509da
  # crate: kessel-proc
  Scenario: Unresolved class references are counted
    Given a loaded build holding a 0x0f value that no spice_gom_type of the build's client.gom holds
    When the build's check runs
    Then spice_check's unresolved_refs row of subject class counts it as missing

  @criterion-01a24321-f288-70e0-8a9f-4128b462b7cf
  # crate: kessel-proc
  Scenario: Unresolved enum references are counted
    Given a loaded build holding a 0x05 value, in a field whose declared tag is 0x05, with no spice_gom_member at value - 1
    When the build's check runs
    Then spice_check's unresolved_refs row of subject enum counts it as missing

  @criterion-01a24321-f288-70e0-8a9f-413db6210eea
  # crate: kessel-proc
  Scenario: String references are not counted
    Given a loaded build
    When the build's check runs
    Then spice_check holds no unresolved_refs row of subject string

  @criterion-01a24321-f289-7f31-a614-4eb8d6dbac98
  # crate: kessel-proc
  Scenario: The guid_proved check counts proved objects
    Given a loaded build
    When the build's check runs
    Then spice_check's guid_proved row of subject 'all' holds the object count as expected, the proved count as found and the rest as missing
