use greenant_hw::autostart::entry;
#[test] fn sign_in_files_are_safe() {
    let l = entry("/opt/green ant/greenant", false).unwrap(); assert!(l.contains("Exec=\"/opt/green ant/greenant\" --hidden\n")); for bad in ["greenant", "/a\nExec=evil", "/a\"b", "/a$(x)", "/a%f", "/a`x"] { assert!(entry(bad, false).is_none(), "{bad}"); }
    let m = entry("/Applications/A&B<c>.app/greenant", true).unwrap(); assert!(m.contains("<string>/Applications/A&amp;B&lt;c&gt;.app/greenant</string>")); assert!(entry("/a\nb", true).is_none());
}
