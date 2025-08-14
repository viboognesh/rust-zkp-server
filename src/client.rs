use std::io::stdin;

use crate::zkp_auth::{
    AuthenticationAnswerRequest, AuthenticationChallengeRequest, RegisterRequest,
    auth_client::AuthClient,
};
use num_bigint::BigUint;
use zkp_server::ZKP;
pub mod zkp_auth {
    include!("./zkp_auth.rs");
}

#[tokio::main]
async fn main() {
    let mut client = AuthClient::connect("http://127.0.0.1:50051")
        .await
        .expect("Could not connect to the server");

    let mut buf = String::new();
    let zkp = ZKP::get_defined_zkp();
    println!("Connected to the server!");

    println!("Please provide username:");
    stdin()
        .read_line(&mut buf)
        .expect("Could not get the username from stdin");
    let username = buf.trim().to_string();
    buf.clear();

    println!("Please provide password:");
    stdin()
        .read_line(&mut buf)
        .expect("Could not get the password from stdin");
    let password = BigUint::from_bytes_be(buf.trim().as_bytes());
    buf.clear();

    let (y1, y2) = zkp.compute_pair(&password);
    let request = RegisterRequest {
        user: username.clone(),
        y1: y1.to_bytes_be(),
        y2: y2.to_bytes_be(),
    };
    let _response = client
        .register(request)
        .await
        .unwrap_or_else(|e| {
            panic!(
                "Could not register user {} with the server: {:?}",
                &username, e
            )
        })
        .into_inner();
    println!("{:?}", _response);

    println!("Successfully registered user {} to server", &username);
    println!("Please enter username and password again to login");
    println!("Please provide username:");
    stdin()
        .read_line(&mut buf)
        .expect("Could not get the username from stdin");
    let username = buf.trim().to_string();
    buf.clear();

    println!("Please provide password:");
    stdin()
        .read_line(&mut buf)
        .expect("Could not get the password from stdin");
    let password = BigUint::from_bytes_be(buf.trim().as_bytes());
    buf.clear();

    let k = ZKP::generate_random_number_below(&zkp.q);
    let (r1, r2) = zkp.compute_pair(&k);

    let request = AuthenticationChallengeRequest {
        user: username.clone(),
        r1: r1.to_bytes_be(),
        r2: r2.to_bytes_be(),
    };

    let auth_challenge_response = client
        .create_authentication_challenge(request)
        .await
        .unwrap_or_else(|e| {
            panic!(
                "Could not create challenge for user {} with the server: {:?}",
                &username, e
            )
        })
        .into_inner();

    println!("{:?}", auth_challenge_response);

    let c = BigUint::from_bytes_be(&auth_challenge_response.c);
    let auth_id = auth_challenge_response.auth_id;

    let s = zkp.solve(&k, &c, &password);

    let request = AuthenticationAnswerRequest {
        auth_id,
        s: s.to_bytes_be(),
    };

    let auth_answer_response = client
        .verify_authentication(request)
        .await
        .unwrap_or_else(|e| {
            panic!(
                "Could not authenticate user {} with the server: {:?}",
                &username, e
            )
        })
        .into_inner();

    println!(
        "Authentication Success! {}",
        auth_answer_response.session_id
    );
}
