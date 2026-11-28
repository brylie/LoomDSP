#!/usr/bin/perl
# Find, measure, or remove the object files in one Cargo unit's out folder
# that nothing in the build still uses.
#
#   perl scripts/unused-objects.pl size OUT     print the KiB they hold
#   perl scripts/unused-objects.pl list OUT     print their paths
#   perl scripts/unused-objects.pl delete OUT   remove them, print the KiB
#
# scripts/sweep-target.sh runs this while it holds Cargo's lock files.
#
# Why they pile up: on macOS, debug builds keep debug info "unpacked", in
# the object files (`*.rcgu.o`) next to the binary. The binary only holds a
# debug map that names them. With incremental builds, each rebuild gives
# every object a new name and never removes the old one, so a test binary
# rebuilt a hundred times keeps a hundred sets of objects.
#
# Which ones are still used: an object that a `.rlib` in the same folder
# holds as a member (`ar t`), or one that an executable in the same folder
# names in its debug map (the OSO lines of `nm -ap`). The age of a file
# says nothing here, because a hard link keeps the time of its first write:
# the objects a binary uses are older than the binary.
#
# The folder is left alone, so nothing is listed, when:
# - it holds no `.rlib` and no executable (an unfinished or odd unit),
# - `ar` or `nm` fails or is missing,
# - an executable has no debug map (Linux and Windows builds, or a build
#   without debug info), or a map that names no object in this folder:
#   then there is no way to tell what it uses.
#
# Sizes count each file once, however many names it has. A file that is
# also linked from `incremental/` frees nothing until rustc drops that
# session, so read the size as an upper bound.
use strict;
use warnings;

my ($mode, $out) = @ARGV;
if (@ARGV != 2 || $mode !~ /^(size|list|delete)$/) {
    print STDERR "Usage: $0 size|list|delete out-folder\n";
    exit 2;
}
$out =~ s{/+$}{};

# Leave the folder alone: zero KiB, or no paths.
sub keep_all {
    print "0\n" unless $mode eq 'list';
    exit 0;
}

# Run a command, its errors hidden, and return its output lines, or undef
# if it failed or is missing.
sub lines_of {
    my @command = @_;
    my $pid = open(my $pipe, '-|') // return undef;
    if ($pid == 0) {
        open(STDERR, '>', '/dev/null');
        exec { $command[0] } @command or exit 127;
    }
    my @lines = <$pipe>;
    close $pipe or return undef;
    chomp @lines;
    return \@lines;
}

opendir(my $dir, $out) or keep_all();
my @names = grep { $_ ne '.' && $_ ne '..' } readdir $dir;
closedir $dir;

my %used;
my $owners = 0;
for my $name (@names) {
    my $path = "$out/$name";
    next if -l $path || !-f $path;
    if ($name =~ /\.rlib$/) {
        my $members = lines_of('ar', 't', $path) or keep_all();
        $used{$_} = 1 for @$members;
        $owners++;
    } elsif ($name !~ /\.(o|d|rmeta|rlib|json|rs|txt)$/ && -x $path) {
        my $symbols = lines_of('nm', '-ap', $path) or keep_all();
        my $here = 0;
        for (@$symbols) {
            next unless /\sOSO\s+(.*)$/;
            my $object = $1;
            next unless index($object, "$out/") == 0;
            $used{substr($object, length($out) + 1)} = 1;
            $here++;
        }
        # A map that names no object here means the binary reads its debug
        # info from somewhere this cannot see: from inside rlibs only, or
        # from a folder spelled another way (a moved target, a symlink).
        keep_all() unless $here;
        $owners++;
    }
}
keep_all() unless $owners;

my @unused = sort grep {
    /\.rcgu\.o$/ && !$used{$_} && !-l "$out/$_" && -f "$out/$_"
} @names;

if ($mode eq 'list') {
    print "$out/$_\n" for @unused;
    exit 0;
}
my (%seen, $kib);
$kib = 0;
for my $name (@unused) {
    my @stat = stat "$out/$name" or next;
    # st_blocks counts 512-byte blocks.
    $kib += $stat[12] / 2 unless $seen{"$stat[0]:$stat[1]"}++;
    if ($mode eq 'delete') {
        unlink "$out/$name" or die "Cannot remove $out/$name: $!\n";
    }
}
printf "%d\n", $kib;
