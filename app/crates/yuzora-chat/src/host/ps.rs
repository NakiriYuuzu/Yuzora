//! The scripts another machine runs where it is Windows, which has no sh: PowerShell
//! (Windows PowerShell 5.1, there on every Windows), answering as the sh scripts in host.rs
//! do, so one parser reads both. Each is sent whole as -EncodedCommand, its arguments in it as
//! base64: nothing given can be read as code, and nothing is quoted.

use base64::Engine as _;

/// What every script starts with: helpers, and the raw standard output (no console encoding
/// between the bytes read and the ones sent).
const PRELUDE: &str = r##"$ErrorActionPreference='SilentlyContinue'
$ProgressPreference='SilentlyContinue'
function D($s){[Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($s))}
$O=[Console]::OpenStandardOutput()
function W([string]$s){$b=[Text.Encoding]::UTF8.GetBytes($s);$O.Write($b,0,$b.Length)}
function X($c){$O.Flush();exit $c}
function U($t){([DateTimeOffset]$t).ToUnixTimeSeconds()}
function L($p,[int]$n){try{$f=[IO.File]::Open($p,'Open','Read','ReadWrite,Delete')}catch{return $null}
try{$b=New-Object byte[] $n;$t=0;while($t -lt $n){$k=$f.Read($b,$t,$n-$t);if($k -le 0){break};$t+=$k}
if($t -lt $n){[Array]::Resize([ref]$b,$t)};return ,$b}finally{$f.Close()}}
function S($p,$n){if([IO.Directory]::Exists($p)){$k='directory';$m=[IO.Directory]::GetLastWriteTimeUtc($p)}elseif([IO.File]::Exists($p)){$k='regular file';$m=[IO.File]::GetLastWriteTimeUtc($p)}else{return}
W ("{0} {1}/{2}`n" -f (U $m),$k,$n)}
$RS=[string][char]30;$GS=[string][char]29
"##;

pub const HOME: &str = r##"W $env:USERPROFILE"##;

/// A small file's bytes (up to 1 MiB), read beside the program writing it.
pub const READ: &str = r##"$b=L $A[0] 1048576;if($null -eq $b){X 3};$O.Write($b,0,$b.Length)"##;

pub const FIRST_LINE: &str = r##"$b=L $A[0] 1048576;if($null -eq $b){X 3}
$i=[Array]::IndexOf($b,[byte]10);if($i -lt 0){$i=$b.Length};$O.Write($b,0,$i)"##;

/// "<mtime> <type>/<name>" for each entry, as stat prints them.
pub const LIST: &str = r##"$d=$A[0];if(-not [IO.Directory]::Exists($d)){X 0}
foreach($e in [IO.Directory]::GetFileSystemEntries($d)){S $e ([IO.Path]::GetFileName($e))}"##;

pub const EACH: &str = r##"$d=$A[0];if(-not [IO.Directory]::Exists($d)){X 0}
foreach($s in [IO.Directory]::GetDirectories($d)){S ([IO.Path]::Combine($s,$A[1])) ([IO.Path]::GetFileName($s)+'/'+$A[1])}"##;

pub const MODIFIED: &str = r##"$p=$A[0]
if([IO.Directory]::Exists($p)){W (U ([IO.Directory]::GetLastWriteTimeUtc($p)))}elseif([IO.File]::Exists($p)){W (U ([IO.File]::GetLastWriteTimeUtc($p)))}else{X 3}"##;

/// "<len> <start>", then the bytes from start, at most cap of them (READ_FROM in host.rs).
pub const READ_FROM: &str = r##"$p=$A[0];$o=[long]$A[1];$cap=[long]$A[2];$tl=[long]$A[3]
if(-not [IO.File]::Exists($p)){X 3}
try{$f=[IO.File]::Open($p,'Open','Read','ReadWrite,Delete')}catch{X 3}
$n=$f.Length;$s=$o
if($n -lt $o){$s=0}
if($s -eq 0 -and $n -gt $tl){$s=$n-$tl}
W ("{0} {1}`n" -f $n,$s)
if($n -gt $s){[void]$f.Seek($s,'Begin');$left=[Math]::Min($cap,$n-$s);$b=New-Object byte[] 65536
while($left -gt 0){$k=$f.Read($b,0,[int][Math]::Min([long]65536,$left));if($k -le 0){break};$O.Write($b,0,$k);$left-=$k}}
$f.Close()"##;

pub const REAL: &str = r##"$p=$A[0];if(-not [IO.Directory]::Exists($p)){X 3}
$r=[IO.Path]::GetFullPath($p);if($r.Length -gt 3){$r=$r.TrimEnd('\','/')};W $r"##;

/// HEADS in host.rs: for each (shape, root) a record separator, then each skill or prompt.
pub const HEADS: &str = r##"for($i=0;$i+1 -lt $A.Count;$i+=2){$r=$A[$i+1];W ($RS+"`n")
if(-not [IO.Directory]::Exists($r)){continue}
if($A[$i] -eq 's'){foreach($d in [IO.Directory]::GetDirectories($r)){$b=L ([IO.Path]::Combine($d,'SKILL.md')) 8192
if($null -ne $b){W ($GS+[IO.Path]::GetFileName($d)+"`n");$O.Write($b,0,$b.Length);W "`n"}}}else{foreach($f in [IO.Directory]::GetFiles($r)){if([IO.Path]::GetExtension($f) -ne '.md'){continue};$b=L $f 8192
if($null -ne $b){W ($GS+[IO.Path]::GetFileNameWithoutExtension($f)+"`n");$O.Write($b,0,$b.Length);W "`n"}}}}"##;

pub const READ_ALL: &str = r##"foreach($p in $A){W $RS;$b=$null;if([IO.File]::Exists($p)){$b=L $p 1048576}
if($null -ne $b){W "1`n";$O.Write($b,0,$b.Length)}else{W "0`n"}}"##;

/// INDEX in host.rs: the root .gitignore, a record separator, then the paths under the folder
/// ("./a/b", folders with a "/"), leaving out .git and the folders the .gitignore names plainly.
pub const INDEX: &str = r##"$root=$A[0];$max=[int]$A[1];if(-not [IO.Directory]::Exists($root)){X 3}
$names=@{};$paths=@{};$gi=[IO.Path]::Combine($root,'.gitignore')
if([IO.File]::Exists($gi)){$txt=[IO.File]::ReadAllText($gi);W $txt
foreach($l in ($txt -split "`n")){$l=$l.TrimEnd([char]13)
if($l -eq '' -or $l.StartsWith('#') -or $l.StartsWith('!') -or $l -match '[*?\[\\]'){continue}
$a=$false;if($l.StartsWith('/')){$a=$true;$l=$l.Substring(1)};$l=$l.TrimEnd('/');if($l -eq ''){continue}
if($l.Contains('/')){$a=$true};if($a){$paths[$l]=1}else{$names[$l]=1}}}
W ("`n"+$RS+"`n")
$n=0;$st=New-Object System.Collections.Stack;$st.Push('')
while($st.Count -gt 0 -and $n -lt $max){$rel=$st.Pop();$dir=$root;if($rel){$dir=[IO.Path]::Combine($root,$rel)}
try{$ents=[IO.Directory]::GetFileSystemEntries($dir)}catch{continue}
foreach($e in $ents){if($n -ge $max){break};$nm=[IO.Path]::GetFileName($e);$r=$nm;if($rel){$r=$rel+'/'+$nm}
if([IO.Directory]::Exists($e)){if($nm -eq '.git' -or $names.ContainsKey($nm) -or $paths.ContainsKey($r)){continue}
W ('./'+$r+"/`n");$n++;$st.Push($r)}else{W ('./'+$r+"`n");$n++}}}"##;

/// "<pid> <parent>" for every process, as ps -A -o pid= -o ppid= prints them.
pub const TABLE: &str = r##"Get-CimInstance Win32_Process -Property ProcessId,ParentProcessId | ForEach-Object {W ("{0} {1}`n" -f $_.ProcessId,$_.ParentProcessId)}"##;

/// When a process started, in seconds since 1970.
pub const START: &str = r##"$p=Get-Process -Id ([int]$A[0]);if(-not $p -or -not $p.StartTime){X 3};W (U $p.StartTime.ToUniversalTime())"##;

/// The command line that runs script with args: each argument is $A[i] in it.
pub fn argv(script: &str, args: &[&str]) -> Vec<String> {
    let b64 = |b: &[u8]| base64::engine::general_purpose::STANDARD.encode(b);
    let list: Vec<String> = args.iter().map(|a| format!("D '{}'", b64(a.as_bytes()))).collect();
    let text = format!("{PRELUDE}$A=@({})\n{script}\n$O.Flush()\n", list.join(";"));
    let wide: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    ["powershell.exe", "-NoLogo", "-NoProfile", "-NonInteractive", "-EncodedCommand"]
        .into_iter()
        .map(str::to_string)
        .chain([b64(&wide)])
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The script a command line carries.
    pub(crate) fn script_of(argv: &[String]) -> String {
        let wide = base64::engine::general_purpose::STANDARD.decode(argv.last().unwrap()).unwrap();
        let units: Vec<u16> = wide.chunks(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
        String::from_utf16(&units).unwrap()
    }

    #[test]
    fn arguments_ride_in_the_script_as_base64_and_never_as_code() {
        let evil = "C:/Users/me/a' ; Remove-Item -Recurse C:/ ; '$(x)\u{1e}全形";
        let argv = argv(READ, &[evil, "2"]);
        assert_eq!(argv[..5], ["powershell.exe", "-NoLogo", "-NoProfile", "-NonInteractive", "-EncodedCommand"]);
        let script = script_of(&argv);
        assert!(!script.contains("Remove-Item"), "an argument is never in the script as text");
        let list = script.split("$A=@(").nth(1).unwrap().split(')').next().unwrap();
        let args: Vec<String> = list
            .split(';')
            .map(|d| {
                let b = d.strip_prefix("D '").unwrap().strip_suffix('\'').unwrap();
                assert!(b.bytes().all(|c| c.is_ascii_alphanumeric() || b"+/=".contains(&c)), "{b}");
                String::from_utf8(base64::engine::general_purpose::STANDARD.decode(b).unwrap()).unwrap()
            })
            .collect();
        assert_eq!(args, [evil, "2"]);
        assert!(script.ends_with(&format!("{READ}\n$O.Flush()\n")));
        assert!(script_of(&super::argv(HOME, &[])).contains("$A=@()\n"));
    }

    /// Windows' longest command line is 32767 characters: what the chat sends fits, many paths too.
    #[test]
    fn a_long_list_of_paths_still_fits_on_one_command_line() {
        let paths: Vec<String> = (0..64).map(|p| format!("C:/Users/someone/.claude/sessions/{}.json", 4_000_000 + p)).collect();
        let args: Vec<&str> = paths.iter().map(String::as_str).collect();
        let len: usize = argv(READ_ALL, &args).iter().map(|a| a.len() + 3).sum();
        assert!(len < 32_000, "{len}");
        let len: usize = argv(INDEX, &["C:/Users/someone/projects/a long folder name", "50000"]).iter().map(|a| a.len() + 3).sum();
        assert!(len < 32_000, "{len}");
    }
}
