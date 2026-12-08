create table public.profiles (
  id uuid primary key references auth.users,
  full_name text
);
alter table public.profiles enable row level security;
create policy "own profile" on public.profiles for all using (auth.uid() = id) with check (auth.uid() = id);
