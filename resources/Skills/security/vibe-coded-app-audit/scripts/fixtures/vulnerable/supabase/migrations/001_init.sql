create table public.profiles (
  id uuid primary key references auth.users,
  full_name text,
  id_photo_url text
);

create table public.messages (
  id bigint generated always as identity primary key,
  body text
);
alter table public.messages enable row level security;
