#!/usr/bin/perl
# A stand-in for `hc connect` with an agent behind it whose screens are written out in hc.set:
#   {"agent", "at": the first one, "typed": what its line holds then, "screens": {name: {"text", "keys": {bytes: name}, "line": 1,
#    "empty": what "{line}" in its text is while nothing is typed there,
#    "pasted": the screen a paste finds instead of this one, "reads": [n, name] after n reads,
#    "restores": ms after an Esc here the line is again what it was before, whatever was typed since,
#    "front": 1 with its cursor before the line until ctrl+e, "keeps": 1 with the line of the screen before}},
#   "late": {bytes, or "paste": ms}: it takes that, and all that is typed after it, only so much later,
#    "hangs": [n, answers]}: the connection that reads the screen for the nth time does nothing any more,
#    with that one answered or not, once hc.hung is there; the others go on
# hc.log has what was typed, each with the screen it went into. What shows is kept beside it, so every
# connection sees the same.
use strict;
use warnings;
use Fcntl ':flock';
use JSON::PP;
use Time::HiRes 'time';
binmode STDOUT;
$| = 1;

my $json = JSON::PP->new->utf8->canonical;
my $framed = 0;

sub slurp { open my $f, '<', $_[0] or return; local $/; return <$f>; }
sub put { open my $f, $_[1], "$0.$_[0]" or die; print $f $_[2]; }

my $set = $json->decode(slurp("$0.set"));

# With the state locked: whatever changes it is one step.
sub with {
    my $does = shift;
    open my $lock, '>', "$0.lock" or die;
    flock $lock, LOCK_EX;
    my $kept = slurp("$0.state");
    my $s = $kept ? $json->decode($kept) : { at => $set->{at}, line => $set->{typed} // '', reads => 0, queue => [] };
    takes($s, (shift @{ $s->{queue} })->[1]) while @{ $s->{queue} } && $s->{queue}[0][0] <= time;
    if ($s->{restored} && $s->{restored}[0] <= time) {
        goes($s, $set->{at});
        $s->{line} = (delete $s->{restored})->[1];
    }
    my $r = $does->($s, $set->{screens}{ $s->{at} });
    put('state', '>', $json->encode($s));
    return $r;
}

sub goes {
    my ($s, $to) = @_;
    return if !defined $to;
    @$s{qw(at reads end)} = ($to, 0, 0);
    @$s{qw(was line)} = ($s->{line}, '') if !$set->{screens}{$to}{keeps};
}

sub types {
    my $bytes = shift;
    utf8::decode($bytes);
    with(sub {
        my $s = shift;
        my $late = $set->{late}{ $bytes =~ /^\e\[200~/ ? 'paste' : $bytes } // 0;
        my $last = @{ $s->{queue} } ? $s->{queue}[-1][0] : 0;
        my $due = time + $late / 1000;
        # Alt with that key.
        my $alone = time - ($s->{esc} // 0) > 0.05;
        $s->{esc} = $bytes eq "\e" ? time : 0;
        return if !$alone;
        return takes($s, $bytes) if !$late && !$last;
        push @{ $s->{queue} }, [ $due > $last ? $due : $last, $bytes ];
    });
}

sub takes {
    my ($s, $bytes) = @_;
    my $screen = $set->{screens}{ $s->{at} };
    # What is before the cursor, and behind it.
    my $front = $screen->{front} && !$s->{end};
    $s->{restored} = [ time + $screen->{restores} / 1000, $s->{was} ] if $bytes eq "\e" && $screen->{restores};
    if ($bytes eq "\x05" && $screen->{line}) {
        $s->{end} = 1;
    } elsif ($front && $bytes =~ /^[\x21-\x7e]$/) {
        $s->{line} = $bytes . $s->{line};
        $s->{typed}++;
    } elsif ($front && $bytes eq "\x7f") {
        $s->{line} = substr $s->{line}, 1 if $s->{typed};
        $s->{typed} = 0;
    } elsif ($front && $bytes eq "\x15") {
    } elsif ($bytes =~ /^\e\[200~(.*)\e\[201~$/s) {
        my $text = $1;
        goes($s, $screen->{pasted});
        $screen = $set->{screens}{ $s->{at} };
        $s->{line} .= $text if $screen->{line};
    } elsif ($bytes =~ /^[\x21-\x7e]$/ && $screen->{line}) {
        $s->{line} .= $bytes;
    } elsif ($bytes =~ /^\x7f+$/ && $screen->{line}) {
        chop $s->{line} for 1 .. length $bytes;
    } elsif ($bytes eq "\x15" && $screen->{line}) {
        $s->{line} =~ s/(?:\n|[^\n]*)$//;
    } elsif (exists $screen->{keys}{$bytes}) {
        put('log', '>>', $json->encode([$s->{at}, $bytes, $s->{line}]) . "\n");
        return goes($s, $screen->{keys}{$bytes});
    }
    put('log', '>>', $json->encode([$s->{at}, $bytes, $s->{line}]) . "\n");
}

sub shows {
    return with(sub {
        my ($s, $screen) = @_;
        if (my $after = $screen->{reads}) {
            goes($s, $after->[1]) if $s->{reads}++ >= $after->[0];
            $screen = $set->{screens}{ $s->{at} };
        }
        my $line = length $s->{line} ? $s->{line} : $screen->{empty} // '';
        (my $text = $screen->{text}) =~ s/\{line\}/$line/;
        return $text;
    });
}

while (1) {
    my $line;
    if ($framed) {
        read(STDIN, my $head, 9) == 9 or last;
        my ($channel, $kind, $length) = unpack 'VCV', $head;
        $line = '';
        read(STDIN, $line, $length) if $length;
        if ($channel) { types($line) if $kind == 6; next; }
    } else {
        $line = <STDIN> // last;
    }
    my $q = $json->decode($line);
    my ($method, $r) = ($q->{method}, undef);
    if ($method eq 'hello') {
        $r = { framed => JSON::PP::true };
    } elsif ($method eq 'terminal.get') {
        $r = { cols => 100, rows => 40, foreground => { name => $set->{agent}, argv => [ $set->{agent} ], pid => 4242, cwd => '/tmp' } };
    } elsif ($method eq 'terminal.attach') {
        $r = { channel => 1, automatic_input => JSON::PP::true };
    } elsif ($method eq 'terminal.read') {
        $r = { text => shows() };
    } elsif ($method eq 'terminal.keys' || $method eq 'terminal.send') {
        # Held while the person types, and typed into whatever shows then: nothing may use them.
        put('log', '>>', $json->encode([$method]) . "\n");
    }
    my $hangs = $method eq 'terminal.read' && $set->{hangs};
    $hangs = 0 if $hangs && with(sub { ++$_[0]{all} }) != $hangs->[0];
    put('hung', '>', '') if $hangs;
    sleep if $hangs && !$hangs->[1];
    my $said = $json->encode({ jsonrpc => '2.0', id => $q->{id}, result => $r });
    print $framed ? pack('VCV', 0, 0, length $said) . $said : "$said\n";
    print pack('VCV', 1, 0, 8), "\e[?2004h" if $method eq 'terminal.attach';
    $framed = 1 if $method eq 'hello';
    sleep if $hangs;
}
