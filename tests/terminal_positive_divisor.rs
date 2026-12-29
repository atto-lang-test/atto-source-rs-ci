//! Narrow typed guard admission: no general dynamic divide or trap substitution.
use atto_compiler::compile;

#[test]
fn terminal_positive_immutable_parameter() {
    for source in [
        "fnc divide(int n,int d):int{if d <= 0 {return -1;}return n/d;}pub fnc main():int{return divide(84,2);}",
        "fnc divide(int n,int d):int{if d <= 0 {return -1;}return n/d;}pub fnc main():int{return divide(84,0);}",
        "fnc divide(int n,int d):int{if d <= 0 {return -1;}return (n+1)/d;}pub fnc main():int{return divide(83,2);}",
        // The parameter is immutable, so the guard still holds further down.
        "fnc divide(int n,int d):int{if d <= 0 {return -1;}const int z = 1;return n/d;}pub fnc main():int{return divide(84,2);}",
        "fnc divide(int n,int d):int{if n < 0 || d <= 0 {return -1;}if n/d > 3 {return 42;}return 0;}pub fnc main():int{return divide(84,2);}",
        "fnc divide(int n,int d):int{if n < 0 {return -1;}const int s = d + 1;if s eq 0 {return -1;}return n/s;}pub fnc main():int{return divide(84,1);}",
    ] {
        assert!(compile(source).is_ok(), "{source}");
    }
}

#[test]
fn unproved_or_non_dominating_divisor_is_still_rejected() {
    for source in [
        "fnc divide(int n,int d):int{return n/d;}pub fnc main():int{return divide(84,2);}",
        "fnc divide(int n,int d):int{if d < 0 {return -1;}return n/d;}pub fnc main():int{return divide(84,0);}",
        "fnc divide(int n,int d):int{if n <= 0 {return -1;}return n/d;}pub fnc main():int{return divide(84,0);}",
        "fnc divide(int n,int d):int{if d <= 0 {const int z = 0;}return n/d;}pub fnc main():int{return divide(84,0);}",
        "fnc divide(int n,int d):int{if d < 0 || d > 9 {return -1;}return n/d;}pub fnc main():int{return divide(84,0);}",
        "fnc divide(int n,int d):int{if d eq 0 {return -1;}return n/d;}pub fnc main():int{return divide(84,-1);}",
        "fnc divide(int n,int d):int{if d <= 0 && n < 0 {return -1;}return n/d;}pub fnc main():int{return divide(84,0);}",
        "fnc divide(int n,int d):int{if n > 0 {if d <= 0 {return -1;}}return n/d;}pub fnc main():int{return divide(-84,0);}",
        "fnc divide(int n,int d):int{let int m = d;if m <= 0 {return -1;}m = 0;return n/m;}pub fnc main():int{return divide(84,1);}",
        "fnc divide(int n,int d):int{if d <= 0 {return -1;}return n/(d-1);}pub fnc main():int{return divide(84,1);}",
    ] {
        assert!(compile(source).is_err(), "{source}");
    }
}
