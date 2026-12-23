#!/usr/bin/perl
# A stand-in for `hc connect` with an agent's model picker behind it: keys move it as they move
# the real one, and terminal.read draws it as tests/screens has it. What it shows is kept beside
# it, so every connection sees the same. For tests and the key-to-event bench.
#   hc.set    the state it starts with: agent=claude|codex|pi|agy, and any of the fields below. foot is
#             codex's status line, deaf how many keys it misses first, late how many reads still
#             show a draft that has gone, long how many models codex has, eight at a time; lag is
#             how many ms behind it draws, stall how many it takes for its first key (the others
#             wait in line), play how many codex's status line keeps the old level after its
#             highest, bare which model has no levels (from 0), scoped how many models pi was set to
#             show; torn is how many ms at most a new page may be drawn in part, over the one before,
#             tail how many ms the last letters of a burst are late in codex's box, rows how high the
#             terminal is, keyless that it has no room for the keys under a list, page how many rows
#             of agy's list there is room for, mute that it doesn't say what was chosen, nodefault
#             that codex's Enter takes a level for the session
#   hc.keys   every key it was sent, and a message as "[draft]"
# It speaks both of hc connect's ways: a line of JSON each, and after a hello with framed, frames with
# what a viewer types on channel 1.
use strict;
use warnings;
use utf8;
use Fcntl ':flock';
use JSON::PP;
use Time::HiRes qw(sleep time);
binmode STDOUT;
$| = 1;

my @LEVELS = qw(low medium high xhigh max);
my %MODELS = (
    claude => ['Default (recommended)', 'Opus 5.6', 'Fable 5.2', 'Sonnet 5.6', 'Haiku 5.5'],
    codex  => ['GPT-6.3-Astra', 'GPT-6.1 Terra', 'GPT-6-Luna'],
    agy    => ['Gemini Neon', 'Gemini Carbon', 'Gemini Helium', 'Gemini Hydrogen', 'Orchestrator', 'Claude Opus 5.5', 'Claude Sonnet 5.5'],
    pi     => ['gpt-6 [mock]', 'gpt-6-fast [mock]', 'mock-a [mock]', 'mock-n [mock]'],
);
my ($FOLD, @OLDER) = ('More models', 'Opus 5', 'Fable 5');
my @PAGE = ('Low', 'Medium (default)', 'High', 'Extra high', "More reasoning\x{2026}");
my @HIGHEST = ('Max', 'Ultra');
my %SHORT = ('Extra high' => 'xhigh', 'Medium (default)' => 'medium');

sub load {
    my $path = -e "$0.state" ? "$0.state" : "$0.set";
    # model, effort: what it has; at: the open page; sel, e: the cursor and the effort in it
    my %s = (agent => 'claude', model => 4, effort => 'medium', at => '', sel => 0, e => 1, draft => '', asks => 0, slow => 0, busy => 0, hint => '', fold => 0, foot => '', deaf => 0, late => 0, long => 0, top => 0, lag => 0, stall => 0, until => 0, queue => '', play => 0, played => 0, was => '', bare => -1, scoped => 0, all => 0,
        torn => 0, whole => 0, over => '', tail => 0, tailed => 0, kept => '', rows => 40, keyless => 0, says => '', page => 7, mute => 0, default => 0, nodefault => 0);
    if (open my $f, '<:utf8', $path) {
        while (<$f>) { chomp; my ($k, $v) = split /=/, $_, 2; $s{$k} = $v if defined $v; }
    }
    return \%s;
}

# What it had drawn by now, lag ms behind.
sub drawn {
    my $s = shift;
    return $s if !$s->{lag} || !open my $f, '<:utf8', "$0.past";
    my %old = %$s;
    my $first = 0;
    while (<$f>) {
        chomp;
        my ($at, @fields) = split /\x01/;
        # The first is what it had drawn before anything was pressed.
        last if $first++ && $at > time - $s->{lag} / 1000;
        for (@fields) { my ($k, $v) = split /=/, $_, 2; $old{$k} = $v; }
    }
    return \%old;
}

sub save {
    my $s = shift;
    $s->{top} = $s->{sel} if $s->{sel} < $s->{top};
    $s->{top} = $s->{sel} - 7 if $s->{sel} > $s->{top} + 7;
    open my $f, '>:utf8', "$0.state" or die;
    print $f "$_=$s->{$_}\n" for sort keys %$s;
    return if !$s->{lag};
    open my $past, '>>:utf8', "$0.past" or die;
    print $past join("\x01", time, map { "$_=$s->{$_}" } sort keys %$s), "\n";
}

sub index_of { my ($x, @l) = @_; for (0 .. $#l) { return $_ if $l[$_] eq $x } return 0; }

# The rows of its list: with fold=1 the last opens more under it, fold=2 is with them open.
sub models {
    my $s = shift;
    return map { "GPT-$_" } 1 .. $s->{long} if $s->{long};
    my @all = @{ $MODELS{ $s->{agent} } };
    return $s->{scoped} && !$s->{all} ? @all[0 .. $s->{scoped} - 1] : @all if $s->{agent} eq 'pi';
    return (@{ $MODELS{ $s->{agent} } }, $s->{fold} ? $FOLD : (), $s->{fold} == 2 ? @OLDER : ());
}

sub enters {
    my ($s, $i) = @_;
    @$s{qw(at picked sel)} = ('effort', $i, index_of($s->{effort}, @LEVELS[0 .. 3]));
}

# pi's: its lists are of the same kind, and "off" is all a model without levels has.
sub press_pi {
    my ($s, $k) = @_;
    my @levels = $s->{model} == $s->{bare} ? 'off' : ('off', @LEVELS[0 .. 2]);
    my @rows = $s->{at} eq 'model' ? models($s) : @levels;
    if ($s->{at}) {
        $s->{sel} = ($s->{sel} + 1) % @rows if $k eq 'down';
        $s->{sel} = ($s->{sel} - 1) % @rows if $k eq 'up';
        if ($k eq 'tab' && $s->{at} eq 'model' && $s->{scoped}) { @$s{qw(all sel)} = (!$s->{all} || 0, 0); }
        if ($k eq 'enter') {
            if ($s->{at} eq 'model') { $s->{model} = $s->{sel}; } else { $s->{effort} = $rows[ $s->{sel} ]; }
        }
        $s->{at} = '' if $k eq 'enter' || $k eq 'esc';
    } elsif ($k eq 'enter' && $s->{draft} =~ m{^/(model|thinking)$}) {
        @$s{qw(at all draft)} = ($1 eq 'model' ? 'model' : 'effort', 0, '');
        $s->{sel} = $s->{at} eq 'model' ? 0 : index_of($s->{effort}, @levels);
    } elsif ($k eq 'shift+tab') {
        $s->{effort} = $levels[ (index_of($s->{effort}, @levels) + 1) % @levels ];
    } elsif ($k eq 'backspace') {
        chop $s->{draft};
    } elsif (length $k == 1) {
        $s->{draft} .= $k;
    }
}

sub draw_pi {
    my $s = shift;
    my $rule = "\x{2500}" x 60;
    my $bare = $s->{model} == $s->{bare};
    my ($name) = split / /, $MODELS{pi}[ $s->{model} ];
    my $foot = "/tmp\n1.2%/100k (auto)          $name" . ($bare ? '' : " \x{2022} $s->{effort}");
    return "ok\n\n$rule\n $s->{draft}\n$rule\n$foot" if !$s->{at};
    my $list = sub {
        my ($have, @l) = @_;
        join '', map { sprintf "%s %s %s\n", $_ == $s->{sel} ? "\x{2192}" : ' ', $_ == $have ? "\x{2713}" : ' ', $l[$_] } 0 .. $#l;
    };
    my $keys = "  Enter to select \x{b7} Ctrl+S to set as default \x{b7} Escape/Ctrl+C to cancel";
    if ($s->{at} eq 'model') {
        my $scope = $s->{scoped} ? "Scope: all | scoped\ntab scope (all/scoped)\n\n" : "Only showing models from configured providers.\n\n";
        return "ok\n\n$rule\n\n$scope>\n\n" . $list->($s->{model}, models($s)) . "\n  Model Name: $name\n\n$keys\n$rule\n$foot";
    }
    my @levels = $bare ? 'off' : ('off', @LEVELS[0 .. 2]);
    my $rows = $list->(index_of($s->{effort}, @levels), @levels);
    $rows =~ s/(?<=.)$/       Some reasoning/gm;
    return "ok\n\n$rule\n\nThinking Level\n\nShift+Tab cycles thinking levels in-session\n\n>\n\n$rows\n$keys\n$rule\n$foot";
}

# agy's: Enter takes a model and the level beside it. The Orchestrator has none.
sub press_agy {
    my ($s, $k) = @_;
    if ($s->{at}) {
        $s->{sel} = ($s->{sel} + ($k eq 'down' ? 1 : -1)) % @{ $MODELS{agy} } if $k eq 'down' || $k eq 'up';
        $s->{e}-- if $k eq 'left' && $s->{e} > 0;
        $s->{e}++ if $k eq 'right' && $s->{e} < 3;
        @$s{qw(model effort)} = ($s->{sel}, $LEVELS[ $s->{e} ]) if $k eq 'enter';
        $s->{says} = "  \x{23bf}  Model set to $MODELS{agy}[ $s->{model} ] (\u$s->{effort})" if $k eq 'enter' && !$s->{mute};
        $s->{at} = '' if $k eq 'enter' || $k eq 'esc';
    } elsif ($k eq 'enter' && $s->{draft} eq '/model') {
        @$s{qw(at draft sel e)} = ('model', '', $s->{model}, index_of($s->{effort}, @LEVELS));
    } elsif ($k eq 'backspace') {
        chop $s->{draft};
    } elsif (length $k == 1) {
        $s->{draft} .= $k;
    }
}

sub draw_agy {
    my $s = shift;
    my $rule = "\x{2500}" x 100;
    my @all = @{ $MODELS{agy} };
    my $foot = "accept-edits \x{b7} $all[ $s->{model} ] \x{b7} $s->{effort}";
    return "\x{25cf} ok\n\n$s->{says}\n\n$rule\n> $s->{draft}\n$rule\n" . ' ' x 60 . $foot if !$s->{at};
    my $from = int($s->{sel} / $s->{page}) * $s->{page};
    my $to = $from + $s->{page} - 1;
    $to = $#all if $to > $#all;
    my $rows = join '', map { ($_ == $s->{sel} ? '> ' : '  ') . $all[$_] . ($_ == $s->{model} ? '   (current)' : '') . "\n" } $from .. $to;
    my $scale = '';
    if ($all[ $s->{sel} ] ne 'Orchestrator') {
        my @dots = map { $_ == $s->{e} ? "\x{25c9}" : "\x{25cb}" } 0 .. 3;
        $scale = "\n  Effort  \x{25c2}      " . join("\x{2500}" x 10, @dots) . "      \x{25b8}\n                low      medium      high       xhigh\n";
    }
    my $window = $s->{page} < @all ? '  [' . ($from + 1) . '-' . ($to + 1) . " of 7 items]\n" : '';
    return "\x{25cf} ok\n\n$rule\nSwitch Model\n\n  Search:\n          \x{2500}\x{2500}\x{2500}\x{2500}\x{2500}\x{2500}\n\n$rows$scale$window\nKeyboard: \x{2191}/\x{2193} Navigate  \x{2190}/\x{2192} Effort  enter Select  esc Go Back\n\n" . ' ' x 60 . $foot;
}

# One key; a page it turns is drawn over the one before.
sub press {
    my ($s, $k) = @_;
    my ($at, $before) = ($s->{at}, $s->{torn} ? draw($s) : '');
    pressed($s, $k);
    return if !$s->{torn} || $s->{at} eq $at;
    $before =~ s/\n/\x02/g;
    @$s{qw(over whole)} = ($before, time + rand($s->{torn}) / 1000);
}

# A terminal too low for the keys under a list.
sub low {
    my ($s, $text) = @_;
    return $s->{keyless} && $s->{at} ? $text =~ s/\n[^\n]*\besc\b[^\n]*$//r : $text;
}

# What a read between two draws has: the rows so far of the new page, and under them those of the one
# before, or nothing yet.
sub torn {
    my ($s, $new) = @_;
    return $new if $s->{whole} <= time;
    my @new = split /\n/, $new, -1;
    my @old = split /\x02/, $s->{over}, -1;
    my $n = int rand(@new + 1);
    return join "\n", @new[0 .. $n - 1], rand() < 0.5 || $n > $#old ? () : @old[$n .. $#old];
}

sub pressed {
    my ($s, $k) = @_;
    return if $s->{deaf} > 0 && $s->{deaf}--;
    if ($s->{stall} && !$s->{until}) { $s->{until} = time + $s->{stall} / 1000; }
    if ($s->{until} > time) { $s->{queue} .= "$k "; return; }
    waited($s);
    return press_pi($s, $k) if $s->{agent} eq 'pi';
    return press_agy($s, $k) if $s->{agent} eq 'agy';
    my @rows = $s->{at} eq 'effort' ? @PAGE : $s->{at} eq 'highest' ? @HIGHEST : models($s);
    if (!$s->{at}) {
        if ($s->{agent} eq 'claude' && $k eq 'alt+p' || $k eq 'enter' && ($s->{draft} eq '/model' || $s->{tail} && $s->{draft} =~ m{^/m})) {
            @$s{qw(at sel e draft)} = ('model', $s->{model}, index_of($s->{effort}, @LEVELS), $k eq 'enter' ? '' : $s->{draft});
        } elsif ($s->{agent} eq 'codex' && $k =~ /^alt\+([.,])$/) {
            my $i = index_of($s->{effort}, @LEVELS) + ($1 eq '.' ? 1 : -1);
            $s->{effort} = $LEVELS[$i] if $i >= 0 && $i < @LEVELS;
        } elsif ($k eq 'ctrl+u') {
            $s->{draft} = '';
        } elsif ($k eq 'backspace') {
            chop $s->{draft};
            # Codex takes what it completes such a draft to.
            $s->{draft} = '/model' if $s->{agent} eq 'codex' && $s->{draft} =~ m{^/};
        } elsif (length $k == 1 && $s->{tail} && $s->{draft} =~ m{^/m}) {
            $s->{tailed} = time + rand($s->{tail}) / 1000 if !length $s->{kept};
            $s->{kept} .= $k;
        } elsif (length $k == 1) {
            $s->{draft} .= $k;
        }
    } elsif ($s->{at} eq 'confirm') {
        $s->{at} = '';
    } elsif ($k eq 'esc') {
        $s->{at} = { highest => 'effort', effort => 'model' }->{ $s->{at} } // '';
        $s->{sel} = $s->{at} eq 'effort' ? $#PAGE : $s->{picked} // 0;
    } elsif ($k eq 'down' || $k eq 'up') {
        $s->{sel} = ($s->{sel} + ($k eq 'down' ? 1 : -1)) % @rows;
    } elsif ($rows[ $s->{sel} ] eq $FOLD) {
        $s->{fold} = 3 - $s->{fold} if $k eq 'enter';
    } elsif ($s->{agent} eq 'claude') {
        $s->{e}-- if $k eq 'left' && $s->{e} > 0;
        $s->{e}++ if $k eq 'right' && $s->{e} < $#LEVELS;
        if ($k eq 's' || $k eq 'enter') {
            if ($s->{asks} && $s->{sel} != $s->{model}) { $s->{at} = 'confirm'; return; }
            @$s{qw(model effort at)} = ($s->{sel}, $LEVELS[ $s->{e} ], '');
            $s->{default} = 1 if $k eq 'enter';
        }
    } elsif ($s->{at} eq 'model') {
        enters($s, $s->{sel}) if $k eq 'enter';
        enters($s, $k - 1) if $k =~ /^[1-9]$/ && $k <= @rows;
    } elsif ($k eq 'enter' || $k eq 's' && !$s->{nodefault}) {
        if ($rows[ $s->{sel} ] =~ /^More/) { @$s{qw(at sel)} = ('highest', 0); return; }
        my $was = $s->{effort};
        @$s{qw(model effort at)} = ($s->{picked}, $SHORT{ $rows[ $s->{sel} ] } // lc $rows[ $s->{sel} ], '');
        (my $name = lc((models($s))[ $s->{model} ])) =~ s/ /-/g;
        $s->{says} = "\x{2022} Model changed to $name $s->{effort}" . ($k eq 's' ? ' for this session only' : '') if !$s->{mute};
        $s->{default} = 1 if $k eq 'enter' && !$s->{nodefault};
        @$s{qw(was played)} = ($was, time + $s->{play} / 1000) if $s->{effort} =~ /^(max|ultra)$/;
    }
}

# The keys that came while it was busy.
sub waited {
    my $s = shift;
    return if !$s->{queue} || $s->{until} > time;
    my @keys = split / /, $s->{queue};
    $s->{queue} = '';
    press($s, $_) for @keys;
}

sub draw {
    my $s = shift;
    return draw_pi($s) if $s->{agent} eq 'pi';
    return draw_agy($s) if $s->{agent} eq 'agy';
    my $rule = "\x{2500}" x 60;
    my @models = models($s);
    my $list = sub {
        my ($mark, $have, @l) = @_;
        join '', map { sprintf "%s %d. %s%s\n", $_ == $s->{sel} ? $mark : ' ', $_ + 1, $l[$_], $_ == $have ? $s->{agent} eq 'codex' ? ' (current)' : " \x{2714}" : '' } 0 .. $#l;
    };
    if ($s->{agent} eq 'codex') {
        if ($s->{long} && $s->{at} eq 'model') {
            my @rows = split /(?<=\n)/, $list->("\x{203a}", $s->{model}, @models);
            s/^(.) \d\d\. /$1     / for @rows;
            my $end = $s->{top} + 7;
            return "\x{2022} Done\n\n\n  Select Model and Effort\n\n" . ($s->{top} ? "\x{2191}\n" : "\n") . join('', @rows[$s->{top} .. $end]) . ($end < $#rows ? "\x{2193}" : '') . "\n  enter select \x{b7} esc back";
        }
        return "\x{2022} Done\n\n\n  Select Model and Effort\n\n\n" . $list->("\x{203a}", $s->{model}, @models) . "\n  enter select \x{b7} esc back" if $s->{at} eq 'model';
        my $hint = $s->{at} eq 'effort' && $s->{sel} == $#PAGE ? 'enter select' : $s->{nodefault} ? 'enter session' : "enter default \x{b7} s session";
        return "\x{2022} Done\n\n\n  Select Reasoning Level for $models[$s->{picked}]\n\n\n" . $list->("\x{203a}", -1, @PAGE) . "\n  $hint \x{b7} esc back" if $s->{at} eq 'effort';
        return "\x{2022} Done\n\n\n  Advanced Reasoning\n\n\n" . $list->("\x{203a}", -1, @HIGHEST) . "\n  $hint \x{b7} esc back" if $s->{at} eq 'highest';
        (my $draft = $s->{draft} || 'Ask Codex to do anything') =~ s/\\n/\n/g;
        (my $foot = $s->{foot}) =~ s/\\n/\n/g;
        $draft = "$s->{says}\n\n\n\x{203a} $draft";
        return "\x{2022} Done\n\n$draft\n\n  $foot" if $foot;
        my $effort = $s->{played} > time ? $s->{was} : $s->{effort};
        return "\x{2022} Done\n\n$draft\n\n  $models[$s->{model}] $effort fast \x{b7} 451K window \x{b7} Context 100% left \x{b7} weekly 9% left\n  ? for shortcuts";
    }
    if ($s->{at} eq 'confirm') {
        return "\x{23fa} ok\n" . "\x{2594}" x 60 . "\n  Switch model?\n  Your next response will be slower and use more tokens\n\n  \x{276f} 1. Yes, switch\n    2. No, go back\n\n  Enter to confirm \x{b7} Esc to cancel";
    }
    if ($s->{at}) {
        (my $rows = $list->("\x{276f}", $s->{model}, @models)) =~ s/^/  /gm;
        my $arrow = $s->{fold} == 2 ? "\x{25be}" : "\x{25b8}";
        $rows =~ s/6\. $FOLD/$arrow   $FOLD/;
        $rows =~ s/(\d+)\. (?=$_$)/$1 - 1 . '. '/gme for @OLDER;
        my $keys = "\x{2191}/\x{2193} to navigate \x{b7}";
        return "\x{23fa} ok\n" . "\x{2594}" x 60 . "\n  Select model\n  Your pick is the default for new sessions.\n\n$rows\n  $keys enter to expand \x{b7} esc to cancel" if $models[ $s->{sel} ] eq $FOLD;
        my $level = ucfirst $LEVELS[ $s->{e} ];
        my $scale = $s->{sel} == $s->{bare} ? '' : "  \x{25cb} $level effort \x{2190}/\x{2192} to adjust\n\n";
        return "\x{23fa} ok\n" . "\x{2594}" x 60 . "\n  Select model\n  Your pick is the default for new sessions.\n\n$rows\n$scale  \x{2191}/\x{2193} to navigate \x{b7} s to use this session only \x{b7} enter to save \x{b7} esc to cancel";
    }
    # "\\n" in it is a line break; with nothing typed Claude Code may show a hint.
    (my $draft = $s->{draft} || $s->{hint}) =~ s/\\n/\n/g;
    my $busy = $s->{busy} ? "\x{273b} Cooking\x{2026} (3s \x{b7} esc to interrupt)\n\n" : '';
    return "\x{23fa} ok\n\n$busy$rule\n\x{276f} $draft\n$rule\n  \x{2726} $models[$s->{model}] \x{b7} 7d\n  ? for shortcuts";
}

my $json = JSON::PP->new->utf8;
my $framed = 0;

sub answer {
    my $said = $json->encode(shift);
    print $framed ? pack('VCV', 0, 0, length $said) . $said : "$said\n";
}

my %SENDS = (
    "\r" => 'enter', "\e" => 'esc', "\t" => 'tab', "\x7f" => 'backspace', ' ' => 'space',
    "\e[A" => 'up', "\e[B" => 'down', "\e[C" => 'right', "\e[D" => 'left', "\e[Z" => 'shift+tab',
);

# The name of the key these bytes are.
sub named {
    my $bytes = shift;
    return $SENDS{$bytes} if $SENDS{$bytes};
    return "alt+$1" if $bytes =~ /^\e(.)$/;
    return 'ctrl+' . chr(ord($bytes) + 96) if $bytes =~ /^[\x01-\x1a]$/;
    return $bytes;
}

sub note { open my $log, '>>:utf8', "$0.keys" or die; print $log "$_[0]\n"; }

sub types {
    my $bytes = shift;
    utf8::decode($bytes);
    open my $lock, '>', "$0.lock" or die;
    flock $lock, LOCK_EX;
    my $s = load();
    if ($bytes =~ /^\e\[200~(.*)\e\[201~$/s) {
        ($s->{draft} .= $1) =~ s/\n/\\n/g;
        $s->{pasted} = 1;
        return save($s);
    }
    my $k = named($bytes);
    if ($k eq 'enter' && delete $s->{pasted}) {
        note("[$s->{draft}]");
        if ($s->{draft} eq '/model') { press($s, $k) } else { $s->{draft} = '' }
        return save($s);
    }
    if ($s->{slow}) { flock $lock, LOCK_UN; sleep 0.006; flock $lock, LOCK_EX; $s = load(); }
    if (length $s->{kept} && $s->{tailed} <= time) { $s->{draft} .= $s->{kept}; $s->{kept} = ''; }
    press($s, $k);
    save($s);
    note($k);
}

while (1) {
    my $line;
    if ($framed) {
        read(STDIN, my $head, 9) == 9 or last;
        my ($channel, $kind, $length) = unpack 'VCV', $head;
        $line = '';
        read(STDIN, $line, $length) if $length;
        if ($channel) { types($line) if $kind == 0 || $kind == 6; next; }
    } else {
        $line = <STDIN> // last;
    }
    my $q = $json->decode($line);
    if ($q->{method} eq 'hello') {
        answer({ jsonrpc => '2.0', id => $q->{id}, result => { framed => JSON::PP::true } });
        $framed = 1;
        next;
    }
    if ($q->{method} eq 'terminal.attach') {
        answer({ jsonrpc => '2.0', id => $q->{id}, result => { channel => 1, automatic_input => JSON::PP::true } });
        print pack('VCV', 1, 0, 8), "\e[?2004h";
        next;
    }
    my ($method, $r) = ($q->{method}, JSON::PP::null);
    open my $lock, '>', "$0.lock" or die;
    flock $lock, LOCK_EX;
    my $s = load();
    if ($s->{queue} && $s->{until} <= time) { waited($s); save($s); }
    # The letters that were late, also those of a command that ran without them.
    if (length $s->{kept} && $s->{tailed} <= time) { $s->{draft} .= $s->{kept}; $s->{kept} = ''; save($s); }
    if ($method eq 'terminal.get') {
        $r = { cols => 100, rows => $s->{rows} + 0, foreground => { name => $s->{agent}, argv => [ $s->{agent} ], pid => 4242, cwd => '/tmp' } };
    } elsif ($method eq 'terminal.read') {
        $r = { text => torn($s, low($s, draw(drawn($s)))) };
        if ($s->{late} > 0) { $s->{draft} = '' unless --$s->{late}; save($s); }
    } elsif ($method eq 'terminal.send') {
        open my $log, '>>:utf8', "$0.keys" or die;
        print $log "[", $s->{draft}, $q->{params}{text}, "]\n";
        close $log;
        $s->{draft} = '';
        save($s);
    } elsif ($method eq 'terminal.keys') {
        for my $k (@{ $q->{params}{keys} }) {
            # As the real ones do: 32 ms a key, drawn some 6 ms after it.
            if ($s->{slow}) { flock $lock, LOCK_UN; sleep 0.006; flock $lock, LOCK_EX; $s = load(); }
            press($s, $k);
            save($s);
            open my $log, '>>:utf8', "$0.keys" or die;
            print $log "$k\n";
            close $log;
            if ($s->{slow}) { flock $lock, LOCK_UN; sleep 0.026; flock $lock, LOCK_EX; }
        }
    }
    close $lock;
    answer({ jsonrpc => '2.0', id => $q->{id}, result => $r });
}
