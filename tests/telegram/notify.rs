use super::*;

#[test]
fn a_problem_is_marked_so_it_reads_differently_on_a_phone() {
    assert_eq!(Severity::Info.prefix(), "");
    assert_eq!(Severity::Problem.prefix(), "PROBLEM ");
}
